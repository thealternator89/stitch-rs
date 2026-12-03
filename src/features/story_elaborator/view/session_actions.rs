use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::{Context, Entity, Window};
use tokio::sync::mpsc;

use crate::app_state::{ActiveView, AppState};
use crate::features::story_elaborator::service::{ElaborationStartRequest, ElaborationStreamEvent};
use crate::infrastructure::notifications::NotificationService;
use crate::infrastructure::providers::build_issue_tracker_provider;
use crate::infrastructure::runtime::{runtime, spawn_tokio};
use crate::ui::components::{ChatSender, open_timeout_modal};

use super::StoryElaboratorView;
use super::state::{ElaboratorStage, FeedItem, RetryableTurn, TurnRollbackSnapshot};

impl StoryElaboratorView {
    pub(super) fn handle_start_elaboration(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.stage != ElaboratorStage::Idle {
            return;
        }

        let Some(ticket_id) = self
            .selected_ticket_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
        else {
            self.validation_error =
                Some("Please search for a ticket or enter a Ticket ID.".to_string());
            cx.notify();
            return;
        };

        let repo_raw = self.repo_path_input.read(cx).value().trim().to_string();
        let repo_path = if repo_raw.is_empty() {
            None
        } else {
            let pb = PathBuf::from(&repo_raw);
            if !pb.is_dir() {
                self.validation_error = Some(format!(
                    "Repository path does not exist or is not a directory: {}",
                    pb.display()
                ));
                cx.notify();
                return;
            }
            Some(pb)
        };

        let branch = {
            let raw = self.branch_input.read(cx).value().trim().to_string();
            if raw.is_empty() {
                "develop".to_string()
            } else {
                raw
            }
        };

        let additional_context = self.additional_context_input.read(cx).value().to_string();
        let model_override = self.selected_model.clone();
        let settings = self.app_state.read(cx).settings.clone();

        let previous_ticket = self.active_ticket_id.take();
        self.active_ticket_id = Some(ticket_id.clone());
        self.validation_error = None;
        self.status_notice = None;
        self.publish_feedback = None;
        self.pending_turn_rollback = None;
        self.feed.clear();
        self.current_suggestions.clear();
        self.plan_markdown.clear();
        self.plan_file_path = None;
        self.is_refining = false;
        self.cumulative_usage = None;
        self.copy_feedback.reset();
        self.reply_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.refinement_input
            .update(cx, |input, cx| input.set_value("", window, cx));

        self.stage = ElaboratorStage::Elaborating;
        self.context_expanded = false;
        self.is_generating = true;
        self.is_waiting_for_user = false;
        self.fetching_ticket = true;
        self.last_retry_turn = Some(RetryableTurn::Start);
        self.session_run_id = self.session_run_id.wrapping_add(1);
        self.ticket_fetch_generation = self.ticket_fetch_generation.wrapping_add(1);
        let run_id = self.session_run_id;
        let fetch_gen = self.ticket_fetch_generation;

        self.ticket_search
            .update(cx, |input, cx| input.set_disabled(true, cx));

        self.app_state.update(cx, |state, cx| {
            state.set_task_status(
                ActiveView::StoryElaborator,
                Some("Fetching ticket details...".to_string()),
            );
            cx.notify();
        });
        cx.notify();

        let view = cx.entity();
        let service = Arc::clone(&self.service);
        let app_state = self.app_state.clone();

        window
            .spawn(cx, async move |cx| {
                let settings_for_fetch = settings.clone();
                let ticket_id_for_fetch = ticket_id.clone();
                let res = spawn_tokio(async move {
                    if let Some(prev) = previous_ticket {
                        service.stop_elaboration(&prev).await;
                    }
                    let provider = build_issue_tracker_provider(&settings_for_fetch)?;
                    let mut ticket = provider.fetch_ticket(&ticket_id_for_fetch).await?;
                    if ticket
                        .id
                        .as_deref()
                        .map(str::trim)
                        .is_none_or(|s| s.is_empty())
                    {
                        ticket.id = Some(ticket_id_for_fetch);
                    }
                    Ok::<_, anyhow::Error>(ticket)
                })
                .await;

                let fetched_ticket = match res {
                    Ok(Ok(ticket)) => ticket,
                    Ok(Err(err)) | Err(err) => {
                        let msg = err.to_string();
                        let _ = cx.update(|_, cx| {
                            view.update(cx, |this, cx| {
                                if this.session_run_id != run_id {
                                    return;
                                }
                                this.reset_to_idle_on_error(msg, fetch_gen, cx);
                            });
                        });
                        return;
                    }
                };

                let mut rx_opt = None;
                let _ = cx.update(|_, cx| {
                    view.update(cx, |this, cx| {
                        if this.session_run_id != run_id {
                            return;
                        }
                        if this.ticket_fetch_generation == fetch_gen {
                            this.fetching_ticket = false;
                        }
                        let effective_id = fetched_ticket
                            .id
                            .clone()
                            .unwrap_or_else(|| ticket_id.clone());
                        this.ticket_search_cache
                            .insert(effective_id.clone(), fetched_ticket.clone());
                        this.active_ticket_id = Some(effective_id);
                        this.fetched_ticket = Some(fetched_ticket.clone());

                        app_state.update(cx, |state, cx| {
                            state.set_task_status(
                                ActiveView::StoryElaborator,
                                Some("Starting elaboration session...".to_string()),
                            );
                            cx.notify();
                        });

                        let rx = this.service.start_elaboration(ElaborationStartRequest {
                            ticket_data: fetched_ticket,
                            repo_path,
                            branch,
                            additional_context,
                            model_override,
                            settings,
                        });
                        rx_opt = Some(rx);
                        cx.notify();
                    });
                });

                if let Some(rx) = rx_opt {
                    Self::drive_turn_stream(view, app_state, run_id, rx, cx).await;
                }
            })
            .detach();
    }

    fn reset_to_idle_on_error(&mut self, msg: String, fetch_gen: u64, cx: &mut Context<Self>) {
        self.stage = ElaboratorStage::Idle;
        self.context_expanded = false;
        self.is_generating = false;
        self.is_waiting_for_user = false;
        self.active_ticket_id = None;
        self.pending_turn_rollback = None;
        if self.ticket_fetch_generation == fetch_gen {
            self.fetching_ticket = false;
        }
        self.validation_error = Some(msg);
        self.ticket_search
            .update(cx, |input, cx| input.set_disabled(false, cx));
        self.app_state.update(cx, |state, cx| {
            state.set_task_status(ActiveView::StoryElaborator, None);
            cx.notify();
        });
        cx.notify();
    }

    pub(super) fn submit_reply_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.stage != ElaboratorStage::Elaborating
            || !self.is_waiting_for_user
            || self.is_generating
        {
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
        let Some(ticket_id) = self.active_ticket_id.clone() else {
            return;
        };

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
        self.dispatch_answer_turn(ticket_id, trimmed, window, cx);
    }

    pub(super) fn submit_refinement(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.stage != ElaboratorStage::PlanCompleted || self.is_generating || self.is_posting {
            return;
        }
        let instructions = self.refinement_input.read(cx).value().trim().to_string();
        if instructions.is_empty() {
            return;
        }
        let Some(ticket_id) = self.active_ticket_id.clone() else {
            return;
        };

        self.status_notice = None;
        self.pending_turn_rollback = Some(TurnRollbackSnapshot {
            feed_len: self.feed.len(),
            stage: self.stage,
            is_waiting_for_user: false,
            suggestions: Vec::new(),
            draft_reply: None,
            draft_refinement: Some(instructions.clone()),
        });
        let previous_plan = self.plan_markdown.clone();
        self.push_refined_plan(previous_plan, cx);
        self.push_chat_item(ChatSender::User, instructions.clone(), cx);

        self.refinement_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.is_refining = false;
        self.publish_feedback = None;
        self.validation_error = None;
        self.stage = ElaboratorStage::Elaborating;
        self.dispatch_answer_turn(ticket_id, instructions, window, cx);
    }

    fn dispatch_answer_turn(
        &mut self,
        ticket_id: String,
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

        self.app_state.update(cx, |state, cx| {
            state.set_task_status(
                ActiveView::StoryElaborator,
                Some("Waiting for Copilot response...".to_string()),
            );
            cx.notify();
        });
        cx.notify();

        let rx = self.service.send_answer(ticket_id, prompt_text);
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
        mut rx: mpsc::UnboundedReceiver<ElaborationStreamEvent>,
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
                        ElaborationStreamEvent::Status(text) => {
                            this.push_status_item(text.clone(), cx);
                            app_state.update(cx, |state, cx| {
                                state.set_task_status(ActiveView::StoryElaborator, Some(text));
                                cx.notify();
                            });
                        }
                        ElaborationStreamEvent::Question {
                            text,
                            suggested_answers,
                        } => {
                            this.is_generating = false;
                            this.is_waiting_for_user = true;
                            this.pending_turn_rollback = None;
                            this.current_suggestions = suggested_answers;
                            this.push_chat_item(ChatSender::Copilot, text, cx);
                            app_state.update(cx, |state, cx| {
                                state.set_task_status(ActiveView::StoryElaborator, None);
                                cx.notify();
                            });
                            NotificationService::show_if_unfocused(
                                window,
                                "Story Elaborator Question",
                                "Copilot has a clarifying question for your ticket.",
                            );
                            cx.notify();
                        }
                        ElaborationStreamEvent::Plan { text, file_path } => {
                            this.plan_markdown = text;
                            this.plan_file_path = file_path;
                            this.plan_version = this.plan_version.wrapping_add(1);
                            this.stage = ElaboratorStage::PlanCompleted;
                            this.is_generating = false;
                            this.is_waiting_for_user = false;
                            this.is_refining = false;
                            this.pending_turn_rollback = None;
                            this.current_suggestions.clear();
                            app_state.update(cx, |state, cx| {
                                state.set_task_status(ActiveView::StoryElaborator, None);
                                cx.notify();
                            });
                            NotificationService::show_if_unfocused(
                                window,
                                "Story Elaborator Complete",
                                "Implementation plan is ready for review.",
                            );
                            cx.notify();
                        }
                        ElaborationStreamEvent::TurnCompleted {
                            received_question,
                            received_plan,
                            cumulative_usage,
                        } => {
                            let ctx_ref = this
                                .active_ticket_id
                                .as_deref()
                                .or(this.selected_ticket_id.as_deref())
                                .map(|id| format!("Ticket - {id}"));
                            let ai_output = if this.stage == ElaboratorStage::PlanCompleted
                                || received_plan
                            {
                                "Implementation Plan"
                            } else {
                                "Elaboration Session"
                            };
                            let model_id = this.selected_model.clone();
                            let existing_sid = this.active_db_session_id;
                            let updated_sid = app_state.update(cx, |state, cx| {
                                state.set_task_status(ActiveView::StoryElaborator, None);
                                let sid = state.upsert_tool_session_usage(
                                    existing_sid,
                                    "Story Elaborator",
                                    ctx_ref.as_deref(),
                                    Some(ai_output),
                                    "Story Elaboration Session",
                                    &model_id,
                                    &cumulative_usage,
                                    received_plan,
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
                                && !received_plan
                                && this.stage == ElaboratorStage::Elaborating
                            {
                                this.is_waiting_for_user = true;
                                this.validation_error = Some(
                                    "Copilot finished the turn without sending a structured question or final plan. Send a follow-up prompt below or click Reset to start over."
                                        .to_string(),
                                );
                            }
                            cx.notify();
                        }
                        ElaborationStreamEvent::TimedOut { timeout_secs } => {
                            this.is_generating = false;
                            if this.stage == ElaboratorStage::Elaborating {
                                this.is_waiting_for_user = true;
                            }
                            this.validation_error = Some(format!(
                                "Story elaboration timed out after {timeout_secs} seconds without Copilot output."
                            ));
                            app_state.update(cx, |state, cx| {
                                state.set_task_status(ActiveView::StoryElaborator, None);
                                cx.notify();
                            });
                            open_timeout = Some((timeout_secs, this.last_retry_turn.clone()));
                            cx.notify();
                        }
                        ElaborationStreamEvent::Cancelled => {
                            this.is_generating = false;
                            app_state.update(cx, |state, cx| {
                                state.set_task_status(ActiveView::StoryElaborator, None);
                                cx.notify();
                            });
                            cx.notify();
                        }
                        ElaborationStreamEvent::Error(msg) => {
                            this.is_generating = false;
                            if this.stage == ElaboratorStage::Elaborating {
                                let has_conversation = this.feed.iter().any(|item| {
                                    matches!(
                                        item,
                                        FeedItem::Chat { .. } | FeedItem::RefinedPlan { .. }
                                    )
                                });
                                if !has_conversation {
                                    this.stop_active_session_only(window, cx);
                                } else {
                                    this.is_waiting_for_user = true;
                                }
                            }
                            this.validation_error = Some(msg);
                            app_state.update(cx, |state, cx| {
                                state.set_task_status(ActiveView::StoryElaborator, None);
                                cx.notify();
                            });
                            cx.notify();
                        }
                    }
                });

                if let Some((secs, retry_turn)) = open_timeout {
                    let view_for_retry = view.clone();
                    open_timeout_modal(
                        "Story Elaborator",
                        secs,
                        move |window, cx| {
                            view_for_retry.update(cx, |this, cx| match retry_turn.clone() {
                                Some(RetryableTurn::Start) => {
                                    this.stop_active_session_only(window, cx);
                                    this.handle_start_elaboration(window, cx);
                                }
                                Some(RetryableTurn::Answer(prompt_text)) => {
                                    if let Some(tid) = this.active_ticket_id.clone() {
                                        this.validation_error = None;
                                        this.dispatch_answer_turn(tid, prompt_text, window, cx);
                                    }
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
        if let Some(snapshot) = self.pending_turn_rollback.take() {
            self.session_run_id = self.session_run_id.wrapping_add(1);
            if let Some(tid) = self.active_ticket_id.clone() {
                let service = Arc::clone(&self.service);
                runtime().spawn(async move {
                    service.cancel_turn(&tid).await;
                });
            }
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
            self.status_notice = Some(if snapshot.stage == ElaboratorStage::PlanCompleted {
                "Refinement cancelled — previous plan kept.".to_string()
            } else {
                "Turn cancelled — reverted to the previous turn.".to_string()
            });
            self.app_state.update(cx, |state, cx| {
                state.set_task_status(ActiveView::StoryElaborator, None);
                cx.notify();
            });
            self.feed_scroll_handle.scroll_to_bottom();
            cx.notify();
        } else {
            self.stop_active_session_only(window, cx);
            self.feed.clear();
            self.current_suggestions.clear();
            self.validation_error = None;
            self.last_retry_turn = None;
            self.status_notice = Some("Turn cancelled.".to_string());
            self.app_state.update(cx, |state, cx| {
                state.set_task_status(ActiveView::StoryElaborator, None);
                cx.notify();
            });
            cx.notify();
        }
    }

    fn stop_active_session_only(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.session_run_id = self.session_run_id.wrapping_add(1);
        self.ticket_fetch_generation = self.ticket_fetch_generation.wrapping_add(1);
        self.pending_turn_rollback = None;
        if let Some(tid) = self.active_ticket_id.take() {
            let service = Arc::clone(&self.service);
            runtime().spawn(async move {
                service.stop_elaboration(&tid).await;
            });
        }
        self.stage = ElaboratorStage::Idle;
        self.context_expanded = false;
        self.is_generating = false;
        self.is_waiting_for_user = false;
        self.fetching_ticket = false;
        self.ticket_search
            .update(cx, |input, cx| input.set_disabled(false, cx));
    }

    pub(super) fn stop_and_reset(
        &mut self,
        cancelled_by_user: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.stop_active_session_only(window, cx);
        self.feed.clear();
        self.current_suggestions.clear();
        self.plan_markdown.clear();
        self.plan_file_path = None;
        self.is_refining = false;
        self.is_posting = false;
        self.publish_feedback = None;
        self.cumulative_usage = None;
        self.active_db_session_id = None;
        self.copy_feedback.reset();
        self.validation_error = None;
        self.last_retry_turn = None;
        self.status_notice = if cancelled_by_user {
            Some("Elaboration session cancelled.".to_string())
        } else {
            None
        };
        self.reply_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.refinement_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.app_state.update(cx, |state, cx| {
            state.set_task_status(ActiveView::StoryElaborator, None);
            cx.notify();
        });
        cx.notify();
    }
}
