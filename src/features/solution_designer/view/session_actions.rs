use std::sync::Arc;

use gpui_kit::{Context, Window};

use crate::features::solution_designer::prompts::{
    AreaDesignMode, LineSelection, PauseSaveTarget, build_live_refinement_prompt,
    build_pause_and_save_prompt,
};
use crate::features::solution_designer::service::{DesignSessionKind, DesignStartRequest};
use crate::features::solution_designer::storage::{
    DesignArea, LoadedProject, README_FILE_NAME, next_area_filename, read_project_file,
};
use crate::infrastructure::runtime::runtime;
use crate::ui::components::{ChatSender, ResetState, open_reset_confirm_modal};

use super::SolutionDesignerView;
use super::state::{
    ActiveSessionContext, FeedItem, RetryableTurn, SelectedTarget, TOOL_NAME, TurnRollbackSnapshot,
    WorkspaceStage,
};

impl SolutionDesignerView {
    pub(super) fn start_ground_rules_session(
        &mut self,
        project: &LoadedProject,
        is_resume: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.flush_pending_autosave(cx).is_err() {
            return;
        }
        let settings = self.app_state.read(cx).settings.clone();
        let req = DesignStartRequest {
            project_dir: project.dir.clone(),
            kind: DesignSessionKind::GroundRules {
                project_name: project.metadata.name.clone(),
                initial_context: project.metadata.initial_context.clone(),
                is_resume,
            },
            model_override: self.selected_model.clone(),
            settings,
        };
        self.selected_target = SelectedTarget::Readme;
        self.just_completed_ground_rules = false;
        self.begin_session_stream(ActiveSessionContext::GroundRules, req, window, cx);
    }

    pub(super) fn start_area_design_session(
        &mut self,
        area: DesignArea,
        mode: AreaDesignMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.flush_pending_autosave(cx).is_err() {
            return;
        }
        let Some(project) = self.active_project.clone() else {
            return;
        };
        let extra_context = self.area_extra_context_input.read(cx).value().to_string();
        let settings = self.app_state.read(cx).settings.clone();
        let area_id = area.id.clone();
        let req = DesignStartRequest {
            project_dir: project.dir.clone(),
            kind: DesignSessionKind::AreaDesign {
                project,
                area,
                extra_context,
                mode,
            },
            model_override: self.selected_model.clone(),
            settings,
        };
        self.selected_target = SelectedTarget::Area(area_id.clone());
        self.begin_session_stream(ActiveSessionContext::AreaDesign(area_id), req, window, cx);
    }

    pub(super) fn start_new_area_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.flush_pending_autosave(cx).is_err() {
            return;
        }
        let Some(project) = self.active_project.clone() else {
            return;
        };
        let title = self
            .new_area_title_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        if title.is_empty() {
            self.validation_error =
                Some("Please enter a title for the new design area.".to_string());
            cx.notify();
            return;
        }
        let extra_context = self.new_area_context_input.read(cx).value().to_string();
        let suggested_file = next_area_filename(&project.metadata.areas, &title);
        let settings = self.app_state.read(cx).settings.clone();

        let req = DesignStartRequest {
            project_dir: project.dir.clone(),
            kind: DesignSessionKind::NewArea {
                project,
                title: title.clone(),
                suggested_file: suggested_file.clone(),
                extra_context,
            },
            model_override: self.selected_model.clone(),
            settings,
        };
        self.begin_session_stream(
            ActiveSessionContext::NewArea {
                title,
                suggested_file,
            },
            req,
            window,
            cx,
        );
    }

    pub(super) fn begin_session_stream(
        &mut self,
        ctx: ActiveSessionContext,
        req: DesignStartRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.validation_error = None;
        self.status_notice = None;
        self.is_refining = false;
        self.attached_refine_lines = None;
        self.pending_turn_rollback = None;
        self.feed.clear();
        self.current_suggestions.clear();
        self.cumulative_usage = None;
        self.active_db_session_id = None;
        self.copy_feedback.reset();
        self.reply_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.refinement_input
            .update(cx, |input, cx| input.set_value("", window, cx));

        self.active_session = Some(ctx);
        self.stage = WorkspaceStage::Interviewing;
        self.is_generating = true;
        self.is_waiting_for_user = false;
        self.pending_pause_save = false;
        self.close_session_after_turn = false;
        self.last_agent_doc_snapshot = None;
        self.last_retry_turn = Some(RetryableTurn::Start(Box::new(req.clone())));
        self.session_run_id = self.session_run_id.wrapping_add(1);
        let run_id = self.session_run_id;

        self.set_task(Some("Starting solution design session...".to_string()), cx);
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

    pub(super) fn submit_reply_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.stage != WorkspaceStage::Interviewing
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
        self.dispatch_answer_turn(trimmed, false, window, cx);
    }

    pub(super) fn pause_and_save_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.stage != WorkspaceStage::Interviewing
            || !self.is_waiting_for_user
            || self.is_generating
        {
            return;
        }
        let Some(active_session) = self.active_session.clone() else {
            return;
        };
        let extra_note_raw = self.reply_input.read(cx).value().trim().to_string();
        let extra_note = (!extra_note_raw.is_empty()).then_some(extra_note_raw);

        let (target_title, target_file) = match &active_session {
            ActiveSessionContext::AreaDesign(area_id)
            | ActiveSessionContext::AreaRefine(area_id) => {
                let area = self
                    .active_project
                    .as_ref()
                    .and_then(|p| p.metadata.areas.iter().find(|a| a.id == *area_id));
                match area {
                    Some(a) => (a.title.clone(), a.file.clone()),
                    None => ("Design Area".to_string(), "design-area.md".to_string()),
                }
            }
            _ => (String::new(), String::new()),
        };

        let target = match &active_session {
            ActiveSessionContext::GroundRules => PauseSaveTarget::GroundRules,
            ActiveSessionContext::ReadmeRefine => PauseSaveTarget::ReadmeRefine,
            ActiveSessionContext::AreaDesign(_) | ActiveSessionContext::AreaRefine(_) => {
                PauseSaveTarget::Area {
                    title: &target_title,
                    file: &target_file,
                }
            }
            ActiveSessionContext::NewArea {
                title,
                suggested_file,
            } => PauseSaveTarget::NewArea {
                title,
                suggested_file,
            },
        };

        let prompt = build_pause_and_save_prompt(target, extra_note.as_deref());

        if extra_note.is_some() {
            self.reply_input
                .update(cx, |input, cx| input.set_value("", window, cx));
        }

        self.validation_error = None;
        self.status_notice = None;
        self.pending_turn_rollback = Some(TurnRollbackSnapshot {
            feed_len: self.feed.len(),
            stage: self.stage,
            is_waiting_for_user: self.is_waiting_for_user,
            suggestions: self.current_suggestions.clone(),
            draft_reply: extra_note.clone(),
            draft_refinement: None,
        });
        self.current_suggestions.clear();

        let feed_text = match extra_note {
            Some(ref note) => format!("Save progress & pause session\n\n{note}"),
            None => "Save progress & pause session".to_string(),
        };
        self.push_chat_item(ChatSender::User, feed_text, cx);
        self.dispatch_answer_turn(prompt, true, window, cx);
        self.set_task(
            Some("Saving progress and pausing session...".to_string()),
            cx,
        );
    }

    pub(super) fn submit_refinement(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.stage != WorkspaceStage::Viewing || self.is_generating {
            return;
        }
        let instructions = self.refinement_input.read(cx).value().trim().to_string();
        if instructions.is_empty() {
            return;
        }
        if self.flush_pending_autosave(cx).is_err() {
            return;
        }
        let Some(project) = self.active_project.clone() else {
            return;
        };

        // Consume the line attachment on this first refinement prompt only.
        let raw_attached = self.attached_refine_lines.take();
        let clamp_for_doc = |doc: &str| {
            let total_lines = if doc.is_empty() {
                0
            } else {
                doc.split('\n').count()
            };
            raw_attached.and_then(|sel| sel.clamp_to_line_count(total_lines))
        };

        let can_reuse_live = match (&self.selected_target, &self.active_session) {
            (
                SelectedTarget::Readme,
                Some(ActiveSessionContext::GroundRules | ActiveSessionContext::ReadmeRefine),
            ) => true,
            (
                SelectedTarget::Area(id),
                Some(ActiveSessionContext::AreaDesign(sid) | ActiveSessionContext::AreaRefine(sid)),
            ) if id == sid => true,
            _ => false,
        };

        self.refinement_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.is_refining = false;
        self.validation_error = None;
        self.status_notice = None;

        if can_reuse_live {
            let target_file = self
                .selected_document_file(&project)
                .unwrap_or_else(|| README_FILE_NAME.to_string());
            let disk_content = read_project_file(&project.dir, &target_file).ok();
            let attached_lines =
                clamp_for_doc(disk_content.as_deref().unwrap_or(&self.doc_markdown));

            self.pending_turn_rollback = Some(TurnRollbackSnapshot {
                feed_len: self.feed.len(),
                stage: self.stage,
                is_waiting_for_user: false,
                suggestions: Vec::new(),
                draft_reply: None,
                draft_refinement: Some(instructions.clone()),
            });
            self.push_chat_item_with_attachment(
                ChatSender::User,
                instructions.clone(),
                attached_lines.map(LineSelection::label),
                cx,
            );
            self.stage = WorkspaceStage::Interviewing;
            if let Some(ref fresh) = disk_content
                && *fresh != self.doc_markdown
            {
                self.doc_markdown = fresh.clone();
                self.doc_last_saved = fresh.clone();
                self.doc_editor
                    .update(cx, |editor, cx| editor.set_value(fresh.clone(), window, cx));
                self.doc_version = self.doc_version.wrapping_add(1);
            }
            let edited_since_last_turn = match (&self.last_agent_doc_snapshot, &disk_content) {
                (Some(prev), Some(curr)) => prev != curr,
                _ => true,
            };
            let prompt = build_live_refinement_prompt(
                &target_file,
                &instructions,
                disk_content.as_deref(),
                edited_since_last_turn,
                attached_lines,
            );
            self.dispatch_answer_turn(prompt, false, window, cx);
        } else {
            let attached_lines = clamp_for_doc(&self.doc_markdown);
            let (target_title, target_file, is_readme, ctx) = match &self.selected_target {
                SelectedTarget::Readme => (
                    "Overview & Ground Rules".to_string(),
                    README_FILE_NAME.to_string(),
                    true,
                    ActiveSessionContext::ReadmeRefine,
                ),
                SelectedTarget::Area(area_id) => {
                    let Some(area) = project
                        .metadata
                        .areas
                        .iter()
                        .find(|a| a.id == *area_id)
                        .cloned()
                    else {
                        return;
                    };
                    (
                        area.title,
                        area.file,
                        false,
                        ActiveSessionContext::AreaRefine(area_id.clone()),
                    )
                }
                SelectedTarget::NewAreaForm => return,
            };

            let settings = self.app_state.read(cx).settings.clone();
            let req = DesignStartRequest {
                project_dir: project.dir.clone(),
                kind: DesignSessionKind::StandaloneRefine {
                    project,
                    target_title,
                    target_file,
                    is_readme,
                    instructions,
                    selected_lines: attached_lines,
                },
                model_override: self.selected_model.clone(),
                settings,
            };
            self.begin_session_stream(ctx, req, window, cx);
        }
    }

    pub(super) fn dispatch_answer_turn(
        &mut self,
        prompt_text: String,
        is_pause_save: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.status_notice = None;
        self.is_generating = true;
        self.is_waiting_for_user = false;
        self.pending_pause_save = is_pause_save;
        self.last_retry_turn = Some(RetryableTurn::Answer {
            prompt: prompt_text.clone(),
            is_pause_save,
        });
        self.session_run_id = self.session_run_id.wrapping_add(1);
        let run_id = self.session_run_id;
        self.set_task(
            Some(if is_pause_save {
                "Saving progress and pausing session...".to_string()
            } else {
                "Waiting for Copilot response...".to_string()
            }),
            cx,
        );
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

    pub(super) fn cancel_active_turn(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_generating {
            return;
        }
        if let Some(snapshot) = self.pending_turn_rollback.take() {
            self.session_run_id = self.session_run_id.wrapping_add(1);
            let service = Arc::clone(&self.service);
            runtime().spawn(async move {
                service.cancel_turn().await;
            });
            self.is_generating = false;
            self.pending_pause_save = false;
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
            self.status_notice = Some(if snapshot.stage == WorkspaceStage::Viewing {
                "Refinement cancelled — previous document kept.".to_string()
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
            self.load_selected_document(window, cx);
            self.status_notice = Some("Turn cancelled.".to_string());
            cx.notify();
        }
    }

    pub(super) fn stop_active_session_only(&mut self, cx: &mut Context<Self>) {
        self.session_run_id = self.session_run_id.wrapping_add(1);
        self.pending_turn_rollback = None;
        self.last_agent_doc_snapshot = None;
        let service = Arc::clone(&self.service);
        runtime().spawn(async move {
            service.stop().await;
        });
        self.active_session = None;
        self.stage = WorkspaceStage::Viewing;
        self.is_generating = false;
        self.is_waiting_for_user = false;
        self.pending_pause_save = false;
        self.close_session_after_turn = false;
        self.set_task(None, cx);
        cx.notify();
    }

    pub(super) fn cancel_interview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_active_session_only(cx);
        self.feed.clear();
        self.current_suggestions.clear();
        self.status_notice = Some("Design session cancelled.".to_string());
        self.reply_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.load_selected_document(window, cx);
        cx.notify();
    }

    pub(super) fn reset_state(&self) -> ResetState {
        if self.stage != WorkspaceStage::Interviewing {
            return ResetState::Clean;
        }
        ResetState::NeedsConfirmation {
            is_running: self.is_generating,
        }
    }

    pub(super) fn request_reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let ResetState::NeedsConfirmation { is_running } = self.reset_state() {
            let view = cx.entity();
            let detail = if is_running {
                "This will cancel the active Copilot design turn and stop the current interview."
            } else {
                "This will discard the in-memory Q&A transcript. (Use Save & Pause in the interview header if you want to keep your progress as an Active draft.)"
            };
            open_reset_confirm_modal(
                TOOL_NAME,
                is_running,
                detail,
                move |window, cx| {
                    view.update(cx, |this, cx| {
                        this.cancel_interview(window, cx);
                    });
                },
                window,
                cx,
            );
        }
    }

    pub(super) fn push_chat_item(
        &mut self,
        sender: ChatSender,
        text: String,
        cx: &mut Context<Self>,
    ) {
        self.push_chat_item_with_attachment(sender, text, None, cx);
    }

    pub(super) fn push_chat_item_with_attachment(
        &mut self,
        sender: ChatSender,
        text: String,
        attachment_label: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let uid = self.next_feed_uid;
        self.next_feed_uid += 1;
        self.feed.push(FeedItem::Chat {
            uid,
            sender,
            text,
            attachment_label,
        });
        self.feed_scroll_handle.scroll_to_bottom();
        cx.notify();
    }
}
