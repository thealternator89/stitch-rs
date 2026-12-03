use std::sync::Arc;

use gpui_kit::{Context, Entity, Window};
use tokio::sync::mpsc;

use crate::app_state::{ActiveView, AppState};
use crate::features::solution_designer::service::DesignStreamEvent;
use crate::features::solution_designer::storage::{
    AreaSaveMode, GroundRulesStatus, reconcile_ground_rules_with_status, record_area_saved,
    sanitize_relative_md_file,
};
use crate::infrastructure::notifications::NotificationService;
use crate::infrastructure::runtime::runtime;
use crate::ui::components::{ChatSender, open_timeout_modal};

use super::SolutionDesignerView;
use super::state::{
    ActiveSessionContext, FeedItem, RetryableTurn, SelectedTarget, SessionCompletePayload,
    TOOL_NAME, WorkspaceStage,
};

impl SolutionDesignerView {
    pub(super) async fn drive_turn_stream(
        view: Entity<Self>,
        app_state: Entity<AppState>,
        run_id: u64,
        mut rx: mpsc::UnboundedReceiver<DesignStreamEvent>,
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
                        DesignStreamEvent::Status(text) => {
                            this.feed.push(FeedItem::Status(text.clone()));
                            this.feed_scroll_handle.scroll_to_bottom();
                            this.set_task(Some(text), cx);
                            cx.notify();
                        }
                        DesignStreamEvent::Question {
                            text,
                            suggested_answers,
                        } => {
                            this.is_generating = false;
                            this.is_waiting_for_user = true;
                            this.pending_pause_save = false;
                            this.pending_turn_rollback = None;
                            this.current_suggestions = suggested_answers;
                            this.push_chat_item(ChatSender::Copilot, text, cx);
                            this.set_task(None, cx);
                            NotificationService::show_if_unfocused(
                                window,
                                "Solution Designer Question",
                                "Copilot has a design question for you.",
                            );
                            cx.notify();
                        }
                        DesignStreamEvent::Complete {
                            file,
                            summary,
                            project_summary,
                            areas,
                            is_partial,
                        } => {
                            this.handle_session_complete(
                                SessionCompletePayload {
                                    file,
                                    summary,
                                    project_summary,
                                    areas,
                                    is_partial,
                                },
                                window,
                                cx,
                            );
                        }
                        DesignStreamEvent::TurnCompleted {
                            received_question,
                            received_complete,
                            cumulative_usage,
                        } => {
                            let ctx_ref = this
                                .active_project
                                .as_ref()
                                .map(|p| {
                                    let session_lbl = this
                                        .active_session
                                        .as_ref()
                                        .map(ActiveSessionContext::label)
                                        .unwrap_or_else(|| "Design".to_string());
                                    format!("{} - {}", p.metadata.name, session_lbl)
                                })
                                .unwrap_or_else(|| "Solution Design".to_string());

                            let ai_output = if received_complete {
                                "Design Doc"
                            } else {
                                "Design Session"
                            };
                            let model_id = this.selected_model.clone();
                            let existing_sid = this.active_db_session_id;
                            let updated_sid = app_state.update(cx, |state, cx| {
                                state.set_task_status(ActiveView::SolutionDesigner, None);
                                let sid = state.upsert_tool_session_usage(
                                    existing_sid,
                                    TOOL_NAME,
                                    Some(&ctx_ref),
                                    Some(ai_output),
                                    "Solution Designer Session",
                                    &model_id,
                                    &cumulative_usage,
                                    received_complete,
                                    cx,
                                );
                                cx.notify();
                                sid
                            });
                            this.active_db_session_id = updated_sid;
                            this.cumulative_usage = Some(cumulative_usage);
                            this.is_generating = false;
                            this.pending_pause_save = false;
                            this.pending_turn_rollback = None;
                            this.close_session_if_requested();
                            if !received_question
                                && !received_complete
                                && this.stage == WorkspaceStage::Interviewing
                            {
                                this.is_waiting_for_user = true;
                                this.validation_error = Some(
                                    "Copilot finished the turn without sending a structured question or completion signal. Send a follow-up prompt below or click End Session."
                                        .to_string(),
                                );
                            }
                            cx.notify();
                        }
                        DesignStreamEvent::TimedOut { timeout_secs } => {
                            this.is_generating = false;
                            this.pending_pause_save = false;
                            this.close_session_if_requested();
                            if this.stage == WorkspaceStage::Interviewing {
                                this.is_waiting_for_user = true;
                            }
                            this.validation_error = Some(format!(
                                "Solution design session timed out after {timeout_secs} seconds without Copilot output."
                            ));
                            this.set_task(None, cx);
                            open_timeout = Some((timeout_secs, this.last_retry_turn.clone()));
                            cx.notify();
                        }
                        DesignStreamEvent::Cancelled => {
                            this.is_generating = false;
                            this.pending_pause_save = false;
                            this.close_session_if_requested();
                            this.set_task(None, cx);
                            cx.notify();
                        }
                        DesignStreamEvent::Error(msg) => {
                            this.is_generating = false;
                            this.pending_pause_save = false;
                            this.close_session_if_requested();
                            if this.stage == WorkspaceStage::Interviewing {
                                this.is_waiting_for_user = true;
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
                                Some(RetryableTurn::Start(req)) => {
                                    let ctx_kind = this
                                        .active_session
                                        .clone()
                                        .unwrap_or(ActiveSessionContext::GroundRules);
                                    this.stop_active_session_only(cx);
                                    this.begin_session_stream(ctx_kind, *req, window, cx);
                                }
                                Some(RetryableTurn::Answer {
                                    prompt: prompt_text,
                                    is_pause_save,
                                }) => {
                                    this.validation_error = None;
                                    this.dispatch_answer_turn(
                                        prompt_text,
                                        is_pause_save,
                                        window,
                                        cx,
                                    );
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

    fn close_session_if_requested(&mut self) {
        if self.close_session_after_turn {
            self.close_session_after_turn = false;
            self.active_session = None;
            let service = Arc::clone(&self.service);
            runtime().spawn(async move {
                service.stop().await;
            });
        }
    }

    pub(super) fn handle_session_complete(
        &mut self,
        payload: SessionCompletePayload,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let SessionCompletePayload {
            file,
            summary,
            project_summary,
            areas,
            is_partial,
        } = payload;
        let Some(mut project) = self.active_project.take() else {
            return;
        };

        let save_as_active = is_partial || self.pending_pause_save;
        self.pending_pause_save = false;

        let ctx = self.active_session.clone();
        match ctx {
            Some(ActiveSessionContext::GroundRules) => {
                let target_status = if save_as_active {
                    GroundRulesStatus::Active
                } else {
                    GroundRulesStatus::Completed
                };
                if let Err(err) = reconcile_ground_rules_with_status(
                    &mut project,
                    &areas,
                    project_summary.as_deref(),
                    target_status,
                ) {
                    self.validation_error = Some(format!("Failed to update .stitch.json: {err}"));
                }
                self.selected_target = SelectedTarget::Readme;
                self.just_completed_ground_rules = !save_as_active;
            }
            Some(ActiveSessionContext::ReadmeRefine) => {
                let current_status = project.metadata.effective_ground_rules_status();
                if save_as_active {
                    if let Err(err) = reconcile_ground_rules_with_status(
                        &mut project,
                        &areas,
                        project_summary.as_deref(),
                        GroundRulesStatus::Active,
                    ) {
                        self.validation_error =
                            Some(format!("Failed to update .stitch.json: {err}"));
                    }
                } else if !areas.is_empty()
                    || project_summary.is_some()
                    || current_status != GroundRulesStatus::Completed
                {
                    let next_status = if current_status == GroundRulesStatus::Active {
                        GroundRulesStatus::Active
                    } else {
                        GroundRulesStatus::Completed
                    };
                    if let Err(err) = reconcile_ground_rules_with_status(
                        &mut project,
                        &areas,
                        project_summary.as_deref(),
                        next_status,
                    ) {
                        self.validation_error =
                            Some(format!("Failed to update .stitch.json: {err}"));
                    }
                }
                self.selected_target = SelectedTarget::Readme;
            }
            Some(ActiveSessionContext::AreaDesign(area_id)) => {
                let fallback_title = project
                    .metadata
                    .areas
                    .iter()
                    .find(|a| a.id == area_id)
                    .map(|a| a.title.clone())
                    .unwrap_or_else(|| "Design Area".to_string());
                let save_mode = if save_as_active {
                    AreaSaveMode::PausedActive
                } else {
                    AreaSaveMode::Completed
                };
                match record_area_saved(
                    &mut project,
                    Some(&area_id),
                    &fallback_title,
                    file.as_deref(),
                    summary.as_deref(),
                    save_mode,
                ) {
                    Ok(updated) => {
                        self.selected_target = SelectedTarget::Area(updated.id);
                    }
                    Err(err) => {
                        self.validation_error =
                            Some(format!("Failed to update .stitch.json: {err}"));
                    }
                }
            }
            Some(ActiveSessionContext::NewArea {
                title,
                suggested_file,
            }) => {
                let effective_file = file
                    .as_deref()
                    .map(|f| sanitize_relative_md_file(f, &title))
                    .unwrap_or(suggested_file);
                let save_mode = if save_as_active {
                    AreaSaveMode::PausedActive
                } else {
                    AreaSaveMode::Completed
                };
                match record_area_saved(
                    &mut project,
                    None,
                    &title,
                    Some(&effective_file),
                    summary.as_deref(),
                    save_mode,
                ) {
                    Ok(created) => {
                        self.selected_target = SelectedTarget::Area(created.id);
                    }
                    Err(err) => {
                        self.validation_error =
                            Some(format!("Failed to update .stitch.json: {err}"));
                    }
                }
            }
            Some(ActiveSessionContext::AreaRefine(area_id)) => {
                let fallback_title = project
                    .metadata
                    .areas
                    .iter()
                    .find(|a| a.id == area_id)
                    .map(|a| a.title.clone())
                    .unwrap_or_else(|| "Design Area".to_string());
                let save_mode = if save_as_active {
                    AreaSaveMode::PausedActive
                } else {
                    AreaSaveMode::Refined
                };
                match record_area_saved(
                    &mut project,
                    Some(&area_id),
                    &fallback_title,
                    file.as_deref(),
                    summary.as_deref(),
                    save_mode,
                ) {
                    Ok(updated) => {
                        self.selected_target = SelectedTarget::Area(updated.id);
                    }
                    Err(err) => {
                        self.validation_error =
                            Some(format!("Failed to update .stitch.json: {err}"));
                    }
                }
            }
            None => {}
        }

        self.active_project = Some(project);
        self.stage = WorkspaceStage::Viewing;
        self.is_generating = false;
        self.is_waiting_for_user = false;
        self.is_refining = false;
        self.pending_turn_rollback = None;
        self.current_suggestions.clear();
        self.set_task(None, cx);
        self.load_selected_document(window, cx);
        self.last_agent_doc_snapshot = Some(self.doc_markdown.clone());
        self.refresh_projects(window, cx);

        if save_as_active {
            self.close_session_after_turn = true;
            self.status_notice = Some(
                "Progress saved (marked Active). Click Continue Interview whenever you're ready to pick up where you left off."
                    .to_string(),
            );
            NotificationService::show_if_unfocused(
                window,
                "Interview Paused",
                summary
                    .as_deref()
                    .unwrap_or("Progress saved to disk. Continue the interview anytime."),
            );
        } else {
            NotificationService::show_if_unfocused(
                window,
                "Solution Design Complete",
                summary
                    .as_deref()
                    .unwrap_or("Markdown documentation has been written to disk."),
            );
        }
        cx.notify();
    }
}
