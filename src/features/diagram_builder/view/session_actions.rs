use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::{Context, Entity, Window};
use tokio::sync::mpsc;

use crate::app_state::{ActiveView, AppState};
use crate::features::diagram_builder::service::{DiagramStartRequest, DiagramStreamEvent};
use crate::infrastructure::notifications::NotificationService;
use crate::infrastructure::runtime::runtime;
use crate::ui::components::{browse_single_directory, open_timeout_modal};

use super::DiagramBuilderView;
use super::state::{
    DiagramPanelMode, FailedValidation, FeedItem, RetryableTurn, TOOL_NAME, TurnRollbackSnapshot,
    ViewScreen,
};

impl DiagramBuilderView {
    pub(super) fn set_task(&self, status: Option<String>, cx: &mut Context<Self>) {
        self.app_state.update(cx, |state, cx| {
            state.set_task_status(ActiveView::DiagramBuilder, status);
            cx.notify();
        });
    }

    pub(super) fn browse_project_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.screen != ViewScreen::Start || self.is_generating {
            return;
        }
        let view = cx.entity();
        browse_single_directory(
            "Select Project Directory (Optional)",
            window,
            cx,
            move |selected, window, cx| {
                view.update(cx, |this, cx| {
                    let path_str = selected.to_string_lossy().to_string();
                    this.project_dir_input.update(cx, |input, cx| {
                        input.set_value(path_str, window, cx);
                    });
                    this.validation_error = None;
                    cx.notify();
                });
            },
        );
    }

    pub(super) fn handle_start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.screen != ViewScreen::Start || self.is_generating {
            return;
        }

        let description = self.description_input.read(cx).value().trim().to_string();
        if description.is_empty() {
            self.validation_error =
                Some("Please describe the diagram you want to create.".to_string());
            cx.notify();
            return;
        }

        let dir_raw = self.project_dir_input.read(cx).value().trim().to_string();
        let project_dir = if dir_raw.is_empty() {
            None
        } else {
            let pb = PathBuf::from(&dir_raw);
            if !pb.is_dir() {
                self.validation_error = Some(format!(
                    "Project directory does not exist or is not a directory: {}",
                    pb.display()
                ));
                cx.notify();
                return;
            }
            Some(pb)
        };

        let settings = self.app_state.read(cx).settings.clone();
        let req = DiagramStartRequest {
            description: description.clone(),
            project_dir: project_dir.clone(),
            model_override: self.selected_model.clone(),
            settings,
            diagram_theme: self.diagram_theme,
        };

        self.validation_error = None;
        self.status_notice = None;
        self.feedback_notice = None;
        self.open_menu = None;
        self.failed_validation = None;
        self.showing_broken_source = false;
        self.pending_turn_rollback = None;
        self.history.clear();
        self.rendered_diagram = None;
        self.rendered_image = None;
        self.zoom = 1.0;
        self.fit_to_view = true;
        self.pan_x = 0.0;
        self.pan_y = 0.0;
        self.feed.clear();
        self.cumulative_usage = None;
        self.active_db_session_id = None;
        self.active_project_dir = project_dir;
        self.active_description = description.clone();
        self.change_input
            .update(cx, |input, cx| input.set_value("", window, cx));

        self.screen = ViewScreen::Workspace;
        self.panel_mode = DiagramPanelMode::Diagram;
        self.push_user_prompt(description, cx);
        self.is_generating = true;
        self.last_retry_turn = Some(RetryableTurn::Start(Box::new(req.clone())));
        self.session_run_id = self.session_run_id.wrapping_add(1);
        let run_id = self.session_run_id;

        self.set_task(Some("Generating Mermaid diagram...".to_string()), cx);
        cx.notify();

        let rx = self.service.start(req);
        let view = cx.entity();
        let app_state = self.app_state.clone();
        window
            .spawn(cx, async move |cx| {
                Self::drive_turn_stream(view, app_state, run_id, rx, cx).await;
            })
            .detach();
    }

    pub(super) fn submit_change_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.screen != ViewScreen::Workspace || self.is_generating {
            return;
        }
        let text = self.change_input.read(cx).value().trim().to_string();
        if text.is_empty() {
            return;
        }
        self.change_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.dispatch_change(text, true, window, cx);
    }

    fn dispatch_change(
        &mut self,
        prompt: String,
        restore_draft: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_generating {
            return;
        }
        self.open_menu = None;
        self.status_notice = None;
        self.pending_turn_rollback = Some(TurnRollbackSnapshot {
            feed_len: self.feed.len(),
            failed_validation: self.failed_validation.clone(),
            draft_change: restore_draft.then(|| prompt.clone()),
        });
        self.failed_validation = None;
        self.showing_broken_source = false;
        self.validation_error = None;
        self.push_user_prompt(prompt.clone(), cx);

        let current_mermaid = self.history.current().map(str::to_string);
        self.dispatch_change_turn(prompt, current_mermaid, window, cx);
    }

    fn dispatch_change_turn(
        &mut self,
        prompt: String,
        current_mermaid: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.status_notice = None;
        self.is_generating = true;
        self.last_retry_turn = Some(RetryableTurn::Change {
            prompt: prompt.clone(),
            current_mermaid: current_mermaid.clone(),
        });
        self.session_run_id = self.session_run_id.wrapping_add(1);
        let run_id = self.session_run_id;

        self.set_task(Some("Updating Mermaid diagram...".to_string()), cx);
        cx.notify();

        let settings = self.app_state.read(cx).settings.clone();
        let rx = self.service.send_change(
            prompt,
            current_mermaid,
            self.diagram_theme,
            self.active_project_dir.clone(),
            self.selected_model.clone(),
            settings,
        );
        let view = cx.entity();
        let app_state = self.app_state.clone();
        window
            .spawn(cx, async move |cx| {
                Self::drive_turn_stream(view, app_state, run_id, rx, cx).await;
            })
            .detach();
    }

    pub(super) fn trigger_retry_fix(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_generating {
            return;
        }
        let Some(failed) = self.failed_validation.clone() else {
            return;
        };
        self.open_menu = None;
        self.status_notice = None;
        self.pending_turn_rollback = Some(TurnRollbackSnapshot {
            feed_len: self.feed.len(),
            failed_validation: Some(failed.clone()),
            draft_change: None,
        });
        self.failed_validation = None;
        self.showing_broken_source = false;
        self.dispatch_retry_fix(failed.broken_mermaid, failed.error, window, cx);
    }

    fn dispatch_retry_fix(
        &mut self,
        broken_mermaid: String,
        error: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.status_notice = None;
        self.is_generating = true;
        self.last_retry_turn = Some(RetryableTurn::RetryFix {
            broken_mermaid: broken_mermaid.clone(),
            error: error.clone(),
        });
        self.session_run_id = self.session_run_id.wrapping_add(1);
        let run_id = self.session_run_id;

        self.set_task(Some("Retrying Mermaid syntax fix...".to_string()), cx);
        cx.notify();

        let settings = self.app_state.read(cx).settings.clone();
        let rx = self.service.retry_fix(
            broken_mermaid,
            error,
            self.diagram_theme,
            self.active_project_dir.clone(),
            self.selected_model.clone(),
            settings,
        );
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
        mut rx: mpsc::UnboundedReceiver<DiagramStreamEvent>,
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
                        DiagramStreamEvent::Status(text) => {
                            this.push_status(text.clone(), false, cx);
                            this.set_task(Some(text), cx);
                        }
                        DiagramStreamEvent::DiagramRendered(rendered) => {
                            this.failed_validation = None;
                            this.showing_broken_source = false;
                            this.pending_turn_rollback = None;
                            this.history.push(rendered.source.clone());
                            this.apply_rendered_diagram(rendered, cx);
                            this.push_status("Diagram updated.".to_string(), false, cx);
                            NotificationService::show_if_unfocused(
                                window,
                                "Diagram Builder",
                                "Mermaid diagram rendered.",
                            );
                        }
                        DiagramStreamEvent::ValidationExhausted {
                            broken_mermaid,
                            error,
                            attempts,
                        } => {
                            this.push_status(
                                format!(
                                    "Could not fix Mermaid syntax after {attempts} attempts: {error}"
                                ),
                                true,
                                cx,
                            );
                            this.failed_validation = Some(FailedValidation {
                                broken_mermaid,
                                error,
                                attempts,
                            });
                            this.pending_turn_rollback = None;
                            NotificationService::show_if_unfocused(
                                window,
                                "Diagram Builder",
                                "Mermaid syntax fix failed after 3 attempts.",
                            );
                            cx.notify();
                        }
                        DiagramStreamEvent::TurnCompleted {
                            cumulative_usage,
                            diagram_updated,
                        } => {
                            this.is_generating = false;
                            this.pending_turn_rollback = None;
                            this.cumulative_usage = Some(cumulative_usage.clone());
                            let ctx_ref = {
                                let short: String =
                                    this.active_description.chars().take(80).collect();
                                if this.active_description.chars().count() > 80 {
                                    format!("Diagram - {short}…")
                                } else {
                                    format!("Diagram - {short}")
                                }
                            };
                            let model_id = this.selected_model.clone();
                            let existing_sid = this.active_db_session_id;
                            let updated_sid = app_state.update(cx, |state, cx| {
                                state.set_task_status(ActiveView::DiagramBuilder, None);
                                let sid = state.upsert_tool_session_usage(
                                    existing_sid,
                                    TOOL_NAME,
                                    Some(&ctx_ref),
                                    Some(if this.history.is_empty() {
                                        "Diagram Session"
                                    } else {
                                        "Mermaid Diagram"
                                    }),
                                    "Diagram Builder Session",
                                    &model_id,
                                    &cumulative_usage,
                                    diagram_updated,
                                    cx,
                                );
                                cx.notify();
                                sid
                            });
                            this.active_db_session_id = updated_sid;
                            cx.notify();
                        }
                        DiagramStreamEvent::TimedOut { timeout_secs } => {
                            this.is_generating = false;
                            this.push_status(
                                format!(
                                    "Request timed out after {timeout_secs} seconds without Copilot output."
                                ),
                                true,
                                cx,
                            );
                            this.set_task(None, cx);
                            open_timeout = Some((timeout_secs, this.last_retry_turn.clone()));
                            cx.notify();
                        }
                        DiagramStreamEvent::Cancelled => {
                            this.is_generating = false;
                            this.set_task(None, cx);
                            cx.notify();
                        }
                        DiagramStreamEvent::Error(msg) => {
                            this.is_generating = false;
                            this.push_status(msg.clone(), true, cx);
                            this.set_task(None, cx);
                            if this.history.is_empty() && this.feed.len() <= 2 {
                                this.validation_error = Some(msg);
                                this.screen = ViewScreen::Start;
                            }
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
                                    this.is_generating = true;
                                    this.session_run_id = this.session_run_id.wrapping_add(1);
                                    let run_id = this.session_run_id;
                                    this.set_task(
                                        Some("Generating Mermaid diagram...".to_string()),
                                        cx,
                                    );
                                    let rx = this.service.start(*req);
                                    let view = cx.entity();
                                    let app_state = this.app_state.clone();
                                    window
                                        .spawn(cx, async move |cx| {
                                            Self::drive_turn_stream(
                                                view, app_state, run_id, rx, cx,
                                            )
                                            .await;
                                        })
                                        .detach();
                                }
                                Some(RetryableTurn::Change {
                                    prompt,
                                    current_mermaid,
                                }) => {
                                    this.dispatch_change_turn(
                                        prompt,
                                        current_mermaid,
                                        window,
                                        cx,
                                    );
                                }
                                Some(RetryableTurn::RetryFix {
                                    broken_mermaid,
                                    error,
                                }) => {
                                    this.dispatch_retry_fix(broken_mermaid, error, window, cx);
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
        self.is_generating = false;
        self.set_task(None, cx);

        if let Some(snapshot) = self.pending_turn_rollback.take() {
            let service = Arc::clone(&self.service);
            runtime().spawn(async move {
                service.cancel_turn().await;
            });
            self.feed.truncate(snapshot.feed_len);
            self.failed_validation = snapshot.failed_validation;
            self.showing_broken_source = false;
            if let Some(draft) = snapshot.draft_change
                && self.change_input.read(cx).value().trim().is_empty()
            {
                self.change_input
                    .update(cx, |input, cx| input.set_value(draft, window, cx));
            }
            self.status_notice =
                Some("Turn cancelled — reverted to the previous turn.".to_string());
            self.feed_scroll_handle.scroll_to_bottom();
        } else {
            let service = Arc::clone(&self.service);
            runtime().spawn(async move {
                service.stop().await;
            });
            self.feed.clear();
            self.failed_validation = None;
            self.showing_broken_source = false;
            self.last_retry_turn = None;
            self.screen = ViewScreen::Start;
            self.status_notice = Some("Diagram generation cancelled.".to_string());
        }
        cx.notify();
    }

    fn push_user_prompt(&mut self, text: String, cx: &mut Context<Self>) {
        self.feed.push(FeedItem::UserPrompt(text));
        self.feed_scroll_handle.scroll_to_bottom();
        cx.notify();
    }

    fn push_status(&mut self, text: String, is_error: bool, cx: &mut Context<Self>) {
        self.feed.push(FeedItem::Status { text, is_error });
        self.feed_scroll_handle.scroll_to_bottom();
        cx.notify();
    }
}
