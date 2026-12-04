use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::{Context, Entity, Window};
use tokio::sync::mpsc;

use crate::app_state::{ActiveView, AppState};
use crate::features::code_explainer::service::{ExplainStartRequest, ExplainStreamEvent};
use crate::infrastructure::notifications::NotificationService;
use crate::infrastructure::runtime::runtime;
use crate::ui::components::{
    ChatSender, browse_single_directory, copy_text_with_feedback, open_timeout_modal,
    save_markdown_file_dialog, suggested_markdown_file_name,
};

use super::CodeExplainerView;
use super::state::{FeedItem, RetryableTurn, Stage, TOOL_NAME, TurnRollbackSnapshot};

impl CodeExplainerView {
    pub(super) fn browse_repo_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.stage != Stage::Idle {
            return;
        }
        let view = cx.entity();
        browse_single_directory(
            "Select Project Directory",
            window,
            cx,
            move |selected, window, cx| {
                view.update(cx, |this, cx| {
                    let path_str = selected.to_string_lossy().to_string();
                    this.repo_path_input.update(cx, |input, cx| {
                        input.set_value(path_str, window, cx);
                    });
                    this.validation_error = None;
                    cx.notify();
                });
            },
        );
    }

    pub(super) fn set_task(&self, status: Option<String>, cx: &mut Context<Self>) {
        self.app_state.update(cx, |state, cx| {
            state.set_task_status(ActiveView::CodeExplainer, status);
            cx.notify();
        });
    }

    pub(super) fn handle_start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.stage != Stage::Idle {
            return;
        }

        let request = self.request_input.read(cx).value().trim().to_string();
        if request.is_empty() {
            self.validation_error =
                Some("Please describe the part of the solution you want explored.".to_string());
            cx.notify();
            return;
        }
        let repo_raw = self.repo_path_input.read(cx).value().trim().to_string();
        if repo_raw.is_empty() {
            self.validation_error = Some("Please select a project directory.".to_string());
            cx.notify();
            return;
        }
        let repo_path = PathBuf::from(&repo_raw);
        if !repo_path.is_dir() {
            self.validation_error = Some(format!(
                "Project path does not exist or is not a directory: {}",
                repo_path.display()
            ));
            cx.notify();
            return;
        }

        let branch = self.branch_input.read(cx).value().trim().to_string();
        let model_override = self.selected_model.clone();
        let settings = self.app_state.read(cx).settings.clone();

        self.validation_error = None;
        self.status_notice = None;
        self.saved_path = None;
        self.pending_turn_rollback = None;
        self.feed.clear();
        self.current_suggestions.clear();
        self.doc_markdown.clear();
        self.is_refining = false;
        self.cumulative_usage = None;
        self.active_db_session_id = None;
        self.copy_feedback.reset();
        self.reply_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.refinement_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.stage = Stage::Investigating;
        self.context_expanded = false;
        self.is_generating = true;
        self.is_waiting_for_user = false;
        self.last_retry_turn = Some(RetryableTurn::Start);
        self.session_run_id = self.session_run_id.wrapping_add(1);
        let run_id = self.session_run_id;

        self.set_task(Some("Starting explainer session...".to_string()), cx);
        cx.notify();

        let rx = self.service.start(ExplainStartRequest {
            repo_path,
            branch,
            request,
            model_override,
            settings,
        });
        let view = cx.entity();
        let app_state = self.app_state.clone();
        window
            .spawn(cx, async move |cx| {
                Self::drive_turn_stream(view, app_state, run_id, rx, cx).await;
            })
            .detach();
    }

    pub(super) fn submit_reply_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.stage != Stage::Investigating || !self.is_waiting_for_user || self.is_generating {
            return;
        }
        let text = self.reply_input.read(cx).value().trim().to_string();
        if text.is_empty() {
            return;
        }
        self.reply_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.submit_answer(text, true, window, cx);
    }

    pub(super) fn submit_answer(
        &mut self,
        answer: String,
        restore_draft: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let trimmed = answer.trim().to_string();
        if trimmed.is_empty() || self.is_generating {
            return;
        }
        self.validation_error = None;
        self.status_notice = None;
        self.pending_turn_rollback = Some(TurnRollbackSnapshot {
            feed_len: self.feed.len(),
            stage: self.stage,
            is_waiting_for_user: self.is_waiting_for_user,
            suggestions: self.current_suggestions.clone(),
            draft_reply: restore_draft.then(|| trimmed.clone()),
            draft_refinement: None,
        });
        self.current_suggestions.clear();
        self.push_chat_item(ChatSender::User, trimmed.clone(), cx);
        self.dispatch_answer_turn(trimmed, window, cx);
    }

    pub(super) fn submit_refinement(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.stage != Stage::DocReady || self.is_generating {
            return;
        }
        let instructions = self.refinement_input.read(cx).value().trim().to_string();
        if instructions.is_empty() {
            return;
        }
        self.status_notice = None;
        self.pending_turn_rollback = Some(TurnRollbackSnapshot {
            feed_len: self.feed.len(),
            stage: self.stage,
            is_waiting_for_user: false,
            suggestions: Vec::new(),
            draft_reply: None,
            draft_refinement: Some(instructions.clone()),
        });
        self.push_chat_item(ChatSender::User, instructions.clone(), cx);
        self.refinement_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.is_refining = false;
        self.saved_path = None;
        self.validation_error = None;
        self.stage = Stage::Investigating;
        self.dispatch_answer_turn(
            format!(
                "Revise the documentation as follows, investigating the code further if needed, then return the full updated documentation as a \"documentation\" message:\n{instructions}"
            ),
            window,
            cx,
        );
    }

    fn dispatch_answer_turn(
        &mut self,
        prompt_text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.status_notice = None;
        self.is_generating = true;
        self.is_waiting_for_user = false;
        self.last_retry_turn = Some(RetryableTurn::Answer(prompt_text.clone()));
        self.session_run_id = self.session_run_id.wrapping_add(1);
        let run_id = self.session_run_id;
        self.set_task(Some("Waiting for Copilot response...".to_string()), cx);
        cx.notify();

        let rx = self.service.send_answer(prompt_text);
        let view = cx.entity();
        let app_state = self.app_state.clone();
        window
            .spawn(cx, async move |cx| {
                Self::drive_turn_stream(view, app_state, run_id, rx, cx).await;
            })
            .detach();
    }

    async fn drive_turn_stream(
        view: Entity<Self>,
        app_state: Entity<AppState>,
        run_id: u64,
        mut rx: mpsc::UnboundedReceiver<ExplainStreamEvent>,
        cx: &mut gpui_kit::AsyncWindowContext,
    ) {
        while let Some(event) = rx.recv().await {
            let _ = cx.update(|window, cx| {
                let mut open_timeout: Option<(u64, Option<RetryableTurn>)> = None;

                view.update(cx, |this, cx| {
                    if this.session_run_id != run_id {
                        return;
                    }
                    match event {
                        ExplainStreamEvent::Status(msg) => {
                            this.push_status_item(msg.clone(), cx);
                            this.set_task(Some(msg), cx);
                        }
                        ExplainStreamEvent::Question {
                            text,
                            suggested_answers,
                        } => {
                            this.is_generating = false;
                            this.is_waiting_for_user = true;
                            this.pending_turn_rollback = None;
                            this.current_suggestions = suggested_answers;
                            this.push_chat_item(ChatSender::Copilot, text, cx);
                            this.set_task(None, cx);
                            NotificationService::show_if_unfocused(
                                window,
                                "Code Explainer Question",
                                "Copilot has a scoping question about your project.",
                            );
                            cx.notify();
                        }
                        ExplainStreamEvent::Documentation(text) => {
                            this.doc_markdown = text;
                            this.doc_version = this.doc_version.wrapping_add(1);
                            this.stage = Stage::DocReady;
                            this.is_generating = false;
                            this.is_waiting_for_user = false;
                            this.is_refining = false;
                            this.pending_turn_rollback = None;
                            this.current_suggestions.clear();
                            this.set_task(None, cx);
                            NotificationService::show_if_unfocused(
                                window,
                                "Code Explainer Complete",
                                "Documentation is ready for review.",
                            );
                            cx.notify();
                        }
                        ExplainStreamEvent::TurnCompleted {
                            received_question,
                            received_documentation,
                            cumulative_usage,
                        } => {
                            let ctx_ref = {
                                let raw = this.request_input.read(cx).value().trim().to_string();
                                let mut short: String = raw.chars().take(80).collect();
                                if raw.chars().count() > 80 {
                                    short.push('…');
                                }
                                format!("Explain - {short}")
                            };
                            let ai_output =
                                if this.stage == Stage::DocReady || received_documentation {
                                    "Documentation"
                                } else {
                                    "Explainer Session"
                                };
                            let model_id = this.selected_model.clone();
                            let existing_sid = this.active_db_session_id;
                            let updated_sid = app_state.update(cx, |state, cx| {
                                state.set_task_status(ActiveView::CodeExplainer, None);
                                let sid = state.upsert_tool_session_usage(
                                    existing_sid,
                                    TOOL_NAME,
                                    Some(&ctx_ref),
                                    Some(ai_output),
                                    "Code Explainer Session",
                                    &model_id,
                                    &cumulative_usage,
                                    received_documentation,
                                    cx,
                                );
                                cx.notify();
                                sid
                            });
                            this.active_db_session_id = updated_sid;
                            this.cumulative_usage = Some(cumulative_usage);
                            this.is_generating = false;
                            this.pending_turn_rollback = None;
                            if !received_question
                                && !received_documentation
                                && this.stage == Stage::Investigating
                            {
                                this.is_waiting_for_user = true;
                                this.validation_error = Some(
                                    "Copilot finished the turn without sending a structured question or the final documentation. Send a follow-up prompt below or click Reset to start over."
                                        .to_string(),
                                );
                            }
                            cx.notify();
                        }
                        ExplainStreamEvent::TimedOut { timeout_secs } => {
                            this.is_generating = false;
                            if this.stage == Stage::Investigating {
                                this.is_waiting_for_user = true;
                            }
                            this.validation_error = Some(format!(
                                "Code explanation timed out after {timeout_secs} seconds without Copilot output."
                            ));
                            this.set_task(None, cx);
                            open_timeout = Some((timeout_secs, this.last_retry_turn.clone()));
                            cx.notify();
                        }
                        ExplainStreamEvent::Cancelled => {
                            this.is_generating = false;
                            this.set_task(None, cx);
                            cx.notify();
                        }
                        ExplainStreamEvent::Error(msg) => {
                            this.is_generating = false;
                            if this.stage == Stage::Investigating {
                                let has_conversation = this
                                    .feed
                                    .iter()
                                    .any(|item| matches!(item, FeedItem::Chat { .. }));
                                if !has_conversation {
                                    this.stop_active_session_only(cx);
                                } else {
                                    this.is_waiting_for_user = true;
                                }
                            }
                            this.validation_error = Some(msg);
                            this.set_task(None, cx);
                            cx.notify();
                        }
                    }
                });

                if let Some((secs, retry_turn)) = open_timeout {
                    let view_for_retry = view.clone();
                    open_timeout_modal(
                        TOOL_NAME,
                        secs,
                        move |window, cx| {
                            view_for_retry.update(cx, |this, cx| match retry_turn.clone() {
                                Some(RetryableTurn::Start) => {
                                    this.stop_active_session_only(cx);
                                    this.handle_start(window, cx);
                                }
                                Some(RetryableTurn::Answer(prompt_text)) => {
                                    this.validation_error = None;
                                    this.dispatch_answer_turn(prompt_text, window, cx);
                                }
                                None => {}
                            });
                        },
                        window,
                        cx,
                    );
                }
            });
        }
    }

    pub(super) fn cancel_active_turn(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_generating {
            return;
        }
        self.session_run_id = self.session_run_id.wrapping_add(1);
        if let Some(snapshot) = self.pending_turn_rollback.take() {
            let service = Arc::clone(&self.service);
            runtime().spawn(async move {
                service.cancel_turn().await;
            });
            self.is_generating = false;
            self.feed.truncate(snapshot.feed_len);
            self.stage = snapshot.stage;
            self.is_waiting_for_user = snapshot.is_waiting_for_user;
            self.current_suggestions = snapshot.suggestions;
            self.validation_error = None;
            if let Some(draft) = snapshot.draft_reply
                && self.reply_input.read(cx).value().trim().is_empty()
            {
                self.reply_input
                    .update(cx, |input, cx| input.set_value(draft, window, cx));
            }
            if let Some(draft) = snapshot.draft_refinement
                && self.refinement_input.read(cx).value().trim().is_empty()
            {
                self.refinement_input
                    .update(cx, |input, cx| input.set_value(draft, window, cx));
            }
            self.is_refining = false;
            self.status_notice = Some(if snapshot.stage == Stage::DocReady {
                "Refinement cancelled — previous documentation kept.".to_string()
            } else {
                "Turn cancelled — reverted to the previous turn.".to_string()
            });
            self.set_task(None, cx);
            self.feed_scroll_handle.scroll_to_bottom();
            cx.notify();
        } else {
            self.stop_active_session_only(cx);
            self.feed.clear();
            self.current_suggestions.clear();
            self.validation_error = None;
            self.last_retry_turn = None;
            self.set_task(None, cx);
            self.status_notice = Some("Turn cancelled.".to_string());
            cx.notify();
        }
    }

    pub(super) fn stop_active_session_only(&mut self, cx: &mut Context<Self>) {
        self.session_run_id = self.session_run_id.wrapping_add(1);
        self.pending_turn_rollback = None;
        let service = Arc::clone(&self.service);
        runtime().spawn(async move {
            service.stop().await;
        });
        self.stage = Stage::Idle;
        self.context_expanded = false;
        self.is_generating = false;
        self.is_waiting_for_user = false;
        cx.notify();
    }

    pub(super) fn stop_and_reset(
        &mut self,
        cancelled_by_user: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.stop_active_session_only(cx);
        self.feed.clear();
        self.current_suggestions.clear();
        self.doc_markdown.clear();
        self.is_refining = false;
        self.saved_path = None;
        self.cumulative_usage = None;
        self.active_db_session_id = None;
        self.copy_feedback.reset();
        self.validation_error = None;
        self.last_retry_turn = None;
        self.status_notice = cancelled_by_user.then(|| "Session cancelled.".to_string());
        self.reply_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.refinement_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.set_task(None, cx);
        cx.notify();
    }

    fn push_chat_item(&mut self, sender: ChatSender, text: String, cx: &mut Context<Self>) {
        let uid = self.next_feed_uid;
        self.next_feed_uid += 1;
        self.feed.push(FeedItem::Chat { uid, sender, text });
        self.feed_scroll_handle.scroll_to_bottom();
        cx.notify();
    }

    fn push_status_item(&mut self, text: String, cx: &mut Context<Self>) {
        self.feed.push(FeedItem::Status(text));
        self.feed_scroll_handle.scroll_to_bottom();
        cx.notify();
    }

    pub(super) fn copy_doc(&mut self, cx: &mut Context<Self>) {
        if self.doc_markdown.trim().is_empty() {
            return;
        }
        let mut copy_feedback = self.copy_feedback;
        copy_text_with_feedback(self.doc_markdown.clone(), &mut copy_feedback, cx, |this| {
            &mut this.copy_feedback
        });
        self.copy_feedback = copy_feedback;
    }

    pub(super) fn save_doc(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.doc_markdown.trim().is_empty() {
            return;
        }
        let markdown = self.doc_markdown.clone();
        let suggested = suggested_markdown_file_name(&markdown, "code-explanation.md");
        let start_dir = {
            let repo_raw = self.repo_path_input.read(cx).value().trim().to_string();
            let pb = PathBuf::from(repo_raw);
            if pb.is_dir() {
                pb
            } else {
                std::env::temp_dir()
            }
        };
        let view = cx.entity();
        save_markdown_file_dialog(
            &start_dir,
            &suggested,
            markdown,
            window,
            cx,
            move |outcome, _, cx| {
                view.update(cx, |this, cx| {
                    this.saved_path = Some(outcome);
                    cx.notify();
                });
            },
        );
    }
}
