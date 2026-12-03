use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use github_copilot_sdk::session::Session;
use serde::Deserialize;
use tokio::sync::{Mutex, mpsc, watch};

use crate::features::incident_report_assistant::prompts::build_incident_report_prompt;
use crate::features::story_elaborator::service::merge_usage;
use crate::infrastructure::copilot::{
    CopilotService, SessionOptions, StreamError, StreamEvent, TurnCancelSlot,
    create_report_intent_tool, resolve_model_override,
};
use crate::infrastructure::runtime::runtime;
use crate::types::{AppSettings, CopilotUsage};

#[derive(Debug, Clone)]
pub struct IncidentStartRequest {
    pub incident_dump: String,
    pub model_override: String,
    pub settings: AppSettings,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IncidentMessage {
    Status(String),
    Question {
        text: String,
        suggested_answers: Vec<String>,
        required: bool,
    },
    Report(String),
}

#[derive(Debug, Clone)]
pub enum IncidentStreamEvent {
    Status(String),
    Question {
        text: String,
        suggested_answers: Vec<String>,
        required: bool,
    },
    Report(String),
    TurnCompleted {
        received_question: bool,
        received_report: bool,
        cumulative_usage: CopilotUsage,
    },
    TimedOut {
        timeout_secs: u64,
    },
    Cancelled,
    Error(String),
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawIncidentMessage {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    suggested_answers: Vec<String>,
    #[serde(default)]
    required: bool,
}

fn is_reserved_quick_response(option: &str) -> bool {
    let normalized = option
        .trim()
        .replace(['\u{2019}', '\u{2018}', '`'], "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    matches!(
        normalized.as_str(),
        "i don't know"
            | "i dont know"
            | "don't know"
            | "dont know"
            | "unknown"
            | "not applicable"
            | "n/a"
            | "na"
    )
}

/// Parses a single JSONL object emitted by the Incident Report Assistant agent.
pub fn parse_incident_jsonl_line(line: &str) -> Option<IncidentMessage> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with("```") {
        return None;
    }
    let raw: RawIncidentMessage = serde_json::from_str(trimmed).ok()?;
    let text = raw.text.trim().to_string();
    if text.is_empty() {
        return None;
    }
    match raw.kind.trim() {
        "status" => Some(IncidentMessage::Status(text)),
        "question" => {
            let suggested_answers = raw
                .suggested_answers
                .into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty() && !is_reserved_quick_response(s))
                .collect();
            Some(IncidentMessage::Question {
                text,
                suggested_answers,
                required: raw.required,
            })
        }
        "report" | "documentation" | "document" => Some(IncidentMessage::Report(text)),
        _ => None,
    }
}

/// Returns `(working_directory, available_tools)` for purely conversational incident interviews.
pub fn resolve_incident_session_tool_config() -> (Option<PathBuf>, Option<Vec<String>>) {
    (None, Some(vec!["custom:report_intent".to_string()]))
}

struct ActiveIncidentEntry {
    session_id: u64,
    cancel_tx: watch::Sender<bool>,
    turn_cancel: TurnCancelSlot,
    session: Arc<Mutex<Option<Arc<Session>>>>,
    cumulative_usage: Arc<Mutex<CopilotUsage>>,
    turn_lock: Arc<Mutex<()>>,
}

/// Manages the single active, multi-turn Incident Report Assistant Copilot session.
pub struct IncidentReportAssistantService {
    copilot: Arc<CopilotService>,
    next_session_id: AtomicU64,
    active: Mutex<Option<ActiveIncidentEntry>>,
}

impl IncidentReportAssistantService {
    pub fn new(copilot: Arc<CopilotService>) -> Self {
        Self {
            copilot,
            next_session_id: AtomicU64::new(1),
            active: Mutex::new(None),
        }
    }

    pub fn start(
        self: &Arc<Self>,
        req: IncidentStartRequest,
    ) -> mpsc::UnboundedReceiver<IncidentStreamEvent> {
        let (tx, rx) = mpsc::unbounded_channel();
        let service = Arc::clone(self);

        runtime().spawn(async move {
            let session_id = service.next_session_id.fetch_add(1, Ordering::Relaxed);
            let (cancel_tx, cancel_rx) = watch::channel(false);
            let turn_cancel = TurnCancelSlot::default();
            let (turn_cancel_rx, _turn_cancel_guard) = turn_cancel.begin_turn();
            let session_slot = Arc::new(Mutex::new(None));
            let cumulative_usage = Arc::new(Mutex::new(CopilotUsage::default()));
            let turn_lock = Arc::new(Mutex::new(()));

            let previous = {
                let mut guard = service.active.lock().await;
                guard.replace(ActiveIncidentEntry {
                    session_id,
                    cancel_tx: cancel_tx.clone(),
                    turn_cancel,
                    session: Arc::clone(&session_slot),
                    cumulative_usage: Arc::clone(&cumulative_usage),
                    turn_lock: Arc::clone(&turn_lock),
                })
            };
            if let Some(prev) = previous {
                let _ = prev.cancel_tx.send(true);
                prev.turn_cancel.cancel_current();
                if let Some(s) = prev.session.lock().await.take() {
                    let _ = s.disconnect().await;
                }
            }

            if *cancel_rx.borrow() || *turn_cancel_rx.borrow() {
                service.remove_if_matching(session_id).await;
                let _ = tx.send(IncidentStreamEvent::Cancelled);
                return;
            }

            let effective_model =
                resolve_model_override(&req.model_override, &req.settings.copilot_model);

            let _ = tx.send(IncidentStreamEvent::Status(
                "Creating Copilot incident report session...".to_string(),
            ));

            let (working_directory, available_tools) = resolve_incident_session_tool_config();
            let session = match service
                .copilot
                .create_session(SessionOptions {
                    token: req.settings.copilot_token.clone(),
                    model: Some(effective_model),
                    working_directory,
                    tools: vec![create_report_intent_tool()],
                    available_tools,
                    streaming: true,
                    label: "Incident Writer".to_string(),
                })
                .await
            {
                Ok(s) => Arc::new(s),
                Err(err) => {
                    service.remove_if_matching(session_id).await;
                    let _ = tx.send(IncidentStreamEvent::Error(err.to_string()));
                    return;
                }
            };

            if *cancel_rx.borrow() || *turn_cancel_rx.borrow() {
                service.remove_if_matching(session_id).await;
                let _ = session.disconnect().await;
                let _ = tx.send(IncidentStreamEvent::Cancelled);
                return;
            }

            *session_slot.lock().await = Some(Arc::clone(&session));

            let prompt = build_incident_report_prompt(
                &req.incident_dump,
                &req.settings.prompts.incident_report_assistant.general,
                &req.settings.prompts.incident_report_assistant.template,
            );

            let _turn_guard = turn_lock.lock().await;
            if *cancel_rx.borrow() || *turn_cancel_rx.borrow() {
                let _ = tx.send(IncidentStreamEvent::Cancelled);
                return;
            }
            let terminal =
                run_turn(&session, &prompt, turn_cancel_rx, &cumulative_usage, &tx).await;
            let _ = tx.send(terminal);
        });

        rx
    }

    pub fn send_answer(
        self: &Arc<Self>,
        answer: String,
    ) -> mpsc::UnboundedReceiver<IncidentStreamEvent> {
        let (tx, rx) = mpsc::unbounded_channel();
        let service = Arc::clone(self);

        runtime().spawn(async move {
            let lookup = {
                let guard = service.active.lock().await;
                guard.as_ref().map(|e| {
                    let (turn_cancel_rx, turn_cancel_guard) = e.turn_cancel.begin_turn();
                    (
                        Arc::clone(&e.session),
                        Arc::clone(&e.cumulative_usage),
                        Arc::clone(&e.turn_lock),
                        e.cancel_tx.subscribe(),
                        turn_cancel_rx,
                        turn_cancel_guard,
                    )
                })
            };
            let Some((
                session_slot,
                cumulative_usage,
                turn_lock,
                session_cancel_rx,
                turn_cancel_rx,
                _turn_cancel_guard,
            )) = lookup
            else {
                let _ = tx.send(IncidentStreamEvent::Error(
                    "No active incident report session found. Please start a new session."
                        .to_string(),
                ));
                return;
            };
            let session = { session_slot.lock().await.clone() };
            let Some(session) = session else {
                let _ = tx.send(IncidentStreamEvent::Error(
                    "Incident report session is not ready yet.".to_string(),
                ));
                return;
            };

            let _turn_guard = turn_lock.lock().await;
            if *session_cancel_rx.borrow() || *turn_cancel_rx.borrow() {
                let _ = tx.send(IncidentStreamEvent::Cancelled);
                return;
            }
            let terminal =
                run_turn(&session, &answer, turn_cancel_rx, &cumulative_usage, &tx).await;
            let _ = tx.send(terminal);
        });

        rx
    }

    /// Cancels only the currently running turn while keeping the active session alive.
    pub async fn cancel_turn(&self) -> bool {
        let guard = self.active.lock().await;
        guard
            .as_ref()
            .is_some_and(|entry| entry.turn_cancel.cancel_current())
    }

    pub async fn stop(&self) -> Option<CopilotUsage> {
        let entry = { self.active.lock().await.take() }?;
        let _ = entry.cancel_tx.send(true);
        entry.turn_cancel.cancel_current();
        if let Some(session) = entry.session.lock().await.take() {
            let _ = session.disconnect().await;
        }
        let usage = entry.cumulative_usage.lock().await.clone();
        Some(usage)
    }

    async fn remove_if_matching(&self, session_id: u64) {
        let mut guard = self.active.lock().await;
        if guard.as_ref().is_some_and(|e| e.session_id == session_id) {
            *guard = None;
        }
    }
}

async fn run_turn(
    session: &Session,
    prompt: &str,
    cancel_rx: watch::Receiver<bool>,
    cumulative_usage: &Arc<Mutex<CopilotUsage>>,
    tx: &mpsc::UnboundedSender<IncidentStreamEvent>,
) -> IncidentStreamEvent {
    if *cancel_rx.borrow() {
        return IncidentStreamEvent::Cancelled;
    }

    let mut received_question = false;
    let mut received_report = false;

    let stream_res = CopilotService::send_and_collect_stream(session, prompt, cancel_rx, |ev| {
        match ev {
            StreamEvent::Status(status) => {
                let _ = tx.send(IncidentStreamEvent::Status(status));
            }
            StreamEvent::JsonLine(line) => {
                if let Some(msg) = parse_incident_jsonl_line(&line) {
                    match msg {
                        IncidentMessage::Status(status) => {
                            let _ = tx.send(IncidentStreamEvent::Status(status));
                        }
                        IncidentMessage::Question {
                            text,
                            suggested_answers,
                            required,
                        } => {
                            received_question = true;
                            let _ = tx.send(IncidentStreamEvent::Question {
                                text,
                                suggested_answers,
                                required,
                            });
                        }
                        IncidentMessage::Report(text) => {
                            received_report = true;
                            let _ = tx.send(IncidentStreamEvent::Report(text));
                        }
                    }
                }
            }
        }
    })
    .await;

    match stream_res {
        Ok(turn_usage) => {
            let updated = {
                let mut total = cumulative_usage.lock().await;
                merge_usage(&mut total, &turn_usage);
                total.clone()
            };
            IncidentStreamEvent::TurnCompleted {
                received_question,
                received_report,
                cumulative_usage: updated,
            }
        }
        Err(StreamError::Timeout(dur)) => IncidentStreamEvent::TimedOut {
            timeout_secs: dur.as_secs().max(1),
        },
        Err(StreamError::Cancelled) => IncidentStreamEvent::Cancelled,
        Err(StreamError::Other(err)) => IncidentStreamEvent::Error(err.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_incident_jsonl_line_handles_required_and_dedupes_quick_responses() {
        let q = r#"{"type": "question", "text": "  What severity was this? ", "suggestedAnswers": ["SEV-1", "I don’t know", "Not Applicable", "SEV-2", "N/A", " "]}"#;
        assert_eq!(
            parse_incident_jsonl_line(q),
            Some(IncidentMessage::Question {
                text: "What severity was this?".to_string(),
                suggested_answers: vec!["SEV-1".to_string(), "SEV-2".to_string()],
                required: false,
            })
        );

        let required_q = r#"{"type": "question", "text": "Which service was affected?", "required": true, "suggestedAnswers": ["Checkout API"]}"#;
        assert_eq!(
            parse_incident_jsonl_line(required_q),
            Some(IncidentMessage::Question {
                text: "Which service was affected?".to_string(),
                suggested_answers: vec!["Checkout API".to_string()],
                required: true,
            })
        );

        let r = r#"{"type": "report", "text": " # Incident Report\n\n## Executive Summary\nAll good. "}"#;
        assert_eq!(
            parse_incident_jsonl_line(r),
            Some(IncidentMessage::Report(
                "# Incident Report\n\n## Executive Summary\nAll good.".to_string()
            ))
        );

        let doc_alias = r##"{"type": "documentation", "text": "# Fallback"}"##;
        assert_eq!(
            parse_incident_jsonl_line(doc_alias),
            Some(IncidentMessage::Report("# Fallback".to_string()))
        );

        let s = r#"{"type": "status", "text": "Drafting report"}"#;
        assert_eq!(
            parse_incident_jsonl_line(s),
            Some(IncidentMessage::Status("Drafting report".to_string()))
        );

        assert!(parse_incident_jsonl_line("```json").is_none());
        assert!(parse_incident_jsonl_line("not json").is_none());
        assert!(parse_incident_jsonl_line(r#"{"type": "question", "text": "   "}"#).is_none());
        assert!(parse_incident_jsonl_line(r#"{"type": "other", "text": "x"}"#).is_none());
    }

    #[test]
    fn resolve_incident_session_tool_config_disables_filesystem_and_locks_to_report_intent() {
        let (dir, tools) = resolve_incident_session_tool_config();
        assert_eq!(dir, None);
        assert_eq!(tools, Some(vec!["custom:report_intent".to_string()]));
    }
}
