use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::{Context, Window};

use crate::app_state::ActiveView;
use crate::features::solution_designer::storage::{
    AreaStatus, GroundRulesStatus, LoadedProject, TrashProjectError, create_project,
    delete_project_permanently, list_projects, load_project, os_trash_name,
    reconcile_ground_rules_with_status, set_area_status, trash_project,
};
use crate::infrastructure::runtime::spawn_tokio;
use crate::ui::components::browse_single_directory;

use super::SolutionDesignerView;
use super::state::{AutosaveState, DocViewMode, SelectedTarget, ViewScreen, WorkspaceStage};

impl SolutionDesignerView {
    pub(super) fn set_task(&self, status: Option<String>, cx: &mut Context<Self>) {
        self.app_state.update(cx, |state, cx| {
            state.set_task_status(ActiveView::SolutionDesigner, status);
            cx.notify();
        });
    }

    pub(super) fn browse_base_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let app_state = self.app_state.clone();
        browse_single_directory(
            "Select Solution Design Directory",
            window,
            cx,
            move |selected, _, cx| {
                app_state.update(cx, |state, cx| {
                    state.settings.solution_design_base_dir = Some(selected);
                    if let Err(err) = state.save_settings() {
                        eprintln!(
                            "Warning: failed to save solution_design_base_dir: {err}"
                        );
                    }
                    cx.notify();
                });
            },
        );
    }

    pub(super) fn refresh_projects(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let base_dir = self
            .app_state
            .read(cx)
            .settings
            .solution_design_base_dir
            .clone();
        self.refresh_projects_for_dir(base_dir, window, cx);
    }

    pub(super) fn refresh_projects_for_dir(
        &mut self,
        base_dir: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(base_dir) = base_dir else {
            self.projects.clear();
            self.projects_loading = false;
            self.projects_error = None;
            cx.notify();
            return;
        };

        self.projects_loading = true;
        self.projects_error = None;
        cx.notify();

        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let res = spawn_tokio(async move { list_projects(&base_dir) }).await;
                let _ = cx.update(|_, cx| {
                    view.update(cx, |this, cx| {
                        this.projects_loading = false;
                        match res {
                            Ok(Ok(list)) => {
                                this.projects = list;
                                this.projects_error = None;
                            }
                            Ok(Err(err)) | Err(err) => {
                                this.projects_error = Some(err.to_string());
                            }
                        }
                        cx.notify();
                    });
                });
            })
            .detach();
    }

    pub(super) fn handle_create_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(base_dir) = self
            .app_state
            .read(cx)
            .settings
            .solution_design_base_dir
            .clone()
        else {
            self.validation_error =
                Some("Please configure a Solution Design Directory first.".to_string());
            cx.notify();
            return;
        };

        let name = self.project_name_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            self.validation_error = Some("Please enter a project name.".to_string());
            cx.notify();
            return;
        }
        let initial_context = self.initial_context_input.read(cx).value().to_string();

        match create_project(&base_dir, &name, &initial_context) {
            Ok(project) => {
                self.validation_error = None;
                self.status_notice = None;
                self.delete_error = None;
                self.project_name_input
                    .update(cx, |input, cx| input.set_value("", window, cx));
                self.initial_context_input
                    .update(cx, |input, cx| input.set_value("", window, cx));

                self.active_project = Some(project.clone());
                self.screen = ViewScreen::Workspace;
                self.selected_target = SelectedTarget::Readme;
                self.doc_view_mode = DocViewMode::Rendered;
                self.just_completed_ground_rules = false;
                self.doc_markdown.clear();
                self.doc_last_saved.clear();
                self.doc_load_error = None;
                self.autosave_state = AutosaveState::Idle;
                self.autosave_generation = self.autosave_generation.wrapping_add(1);
                self.last_agent_doc_snapshot = None;
                self.editor_selection_lines = None;
                self.attached_refine_lines = None;
                self.doc_editor
                    .update(cx, |editor, cx| editor.set_value("", window, cx));
                self.refresh_projects(window, cx);
                self.start_ground_rules_session(&project, false, window, cx);
            }
            Err(err) => {
                self.validation_error = Some(err.to_string());
                cx.notify();
            }
        }
    }

    pub(super) fn open_project(
        &mut self,
        project: LoadedProject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let project_dir = project.dir.clone();
        let reloaded = load_project(&project_dir).unwrap_or(project);
        self.active_project = Some(reloaded);
        self.screen = ViewScreen::Workspace;
        self.selected_target = SelectedTarget::Readme;
        self.doc_view_mode = DocViewMode::Rendered;
        self.stage = WorkspaceStage::Viewing;
        self.active_session = None;
        self.just_completed_ground_rules = false;
        self.pending_pause_save = false;
        self.close_session_after_turn = false;
        self.is_refining = false;
        self.editor_selection_lines = None;
        self.attached_refine_lines = None;
        self.validation_error = None;
        self.status_notice = None;
        self.delete_error = None;
        self.autosave_state = AutosaveState::Idle;
        self.autosave_generation = self.autosave_generation.wrapping_add(1);
        self.last_agent_doc_snapshot = None;
        self.feed.clear();
        self.current_suggestions.clear();
        self.cumulative_usage = None;
        self.active_db_session_id = None;
        self.area_extra_context_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.refinement_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.load_selected_document(window, cx);
        cx.notify();
    }

    pub(super) fn reload_active_project_from_disk(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(project) = self.active_project.as_ref() else {
            return;
        };
        match load_project(&project.dir) {
            Ok(reloaded) => {
                self.active_project = Some(reloaded);
                self.validation_error = None;
                self.load_selected_document(window, cx);
            }
            Err(err) => {
                self.validation_error = Some(format!("Failed to reload project: {err}"));
            }
        }
        cx.notify();
    }

    pub(super) fn execute_delete_project(
        &mut self,
        project: LoadedProject,
        permanent: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.deleting_project_dir.is_some() {
            return;
        }
        let Some(base_dir) = self
            .app_state
            .read(cx)
            .settings
            .solution_design_base_dir
            .clone()
        else {
            let msg = "Solution Design base directory is not configured.".to_string();
            self.delete_error = Some(msg.clone());
            self.validation_error = Some(msg);
            cx.notify();
            return;
        };

        let project_dir = project.dir.clone();
        let project_name = project.metadata.name.clone();
        self.deleting_project_dir = Some(project_dir.clone());
        self.delete_error = None;
        self.validation_error = None;
        self.status_notice = None;

        let is_active = self
            .active_project
            .as_ref()
            .is_some_and(|p| p.dir == project_dir);
        let service_to_stop = if is_active {
            self.autosave_generation = self.autosave_generation.wrapping_add(1);
            self.session_run_id = self.session_run_id.wrapping_add(1);
            self.pending_turn_rollback = None;
            self.last_agent_doc_snapshot = None;
            self.is_generating = false;
            self.is_waiting_for_user = false;
            self.pending_pause_save = false;
            self.close_session_after_turn = false;
            self.active_session = None;
            self.stage = WorkspaceStage::Viewing;
            self.set_task(None, cx);
            Some(Arc::clone(&self.service))
        } else {
            None
        };
        cx.notify();

        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let res = spawn_tokio(async move {
                    if let Some(svc) = service_to_stop {
                        svc.stop().await;
                    }
                    tokio::task::spawn_blocking(move || {
                        if permanent {
                            delete_project_permanently(&base_dir, &project_dir)
                        } else {
                            trash_project(&base_dir, &project_dir)
                        }
                    })
                    .await
                })
                .await;

                let _ = cx.update(|window, cx| {
                    view.update(cx, |this, cx| {
                        this.deleting_project_dir = None;
                        match res {
                            Ok(Ok(Ok(()))) => {
                                let notice = if permanent {
                                    format!("Permanently deleted \"{project_name}\".")
                                } else {
                                    format!(
                                        "Moved \"{project_name}\" to the {}.",
                                        os_trash_name()
                                    )
                                };
                                this.finish_project_deleted(&project.dir, notice, window, cx);
                            }
                            Ok(Ok(Err(TrashProjectError::NotFound(_)))) => {
                                this.finish_project_deleted(
                                    &project.dir,
                                    format!(
                                        "Project \"{project_name}\" was already removed from disk."
                                    ),
                                    window,
                                    cx,
                                );
                            }
                            Ok(Ok(Err(TrashProjectError::TrashFailed(reason)))) if !permanent => {
                                this.open_permanent_delete_confirm_modal(
                                    project, reason, window, cx,
                                );
                                cx.notify();
                            }
                            Ok(Ok(Err(err))) => {
                                let msg = err.to_string();
                                this.delete_error = Some(msg.clone());
                                this.validation_error = Some(msg);
                                cx.notify();
                            }
                            Ok(Err(join_err)) => {
                                let msg = format!("Delete task failed: {join_err}");
                                this.delete_error = Some(msg.clone());
                                this.validation_error = Some(msg);
                                cx.notify();
                            }
                            Err(err) => {
                                let msg = format!("Delete task failed: {err}");
                                this.delete_error = Some(msg.clone());
                                this.validation_error = Some(msg);
                                cx.notify();
                            }
                        }
                    });
                });
            })
            .detach();
    }

    fn finish_project_deleted(
        &mut self,
        project_dir: &PathBuf,
        notice: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .active_project
            .as_ref()
            .is_some_and(|p| &p.dir == project_dir)
        {
            self.screen = ViewScreen::Landing;
            self.active_project = None;
            self.selected_target = SelectedTarget::Readme;
            self.stage = WorkspaceStage::Viewing;
            self.active_session = None;
            self.doc_view_mode = DocViewMode::Rendered;
            self.doc_markdown.clear();
            self.doc_last_saved.clear();
            self.doc_load_error = None;
            self.autosave_state = AutosaveState::Idle;
            self.autosave_generation = self.autosave_generation.wrapping_add(1);
            self.last_agent_doc_snapshot = None;
            self.editor_selection_lines = None;
            self.attached_refine_lines = None;
            self.doc_editor
                .update(cx, |editor, cx| editor.set_value("", window, cx));
            self.is_refining = false;
            self.feed.clear();
            self.current_suggestions.clear();
            self.cumulative_usage = None;
            self.active_db_session_id = None;
            self.last_retry_turn = None;
            self.validation_error = None;
            self.set_task(None, cx);
        }

        self.projects.retain(|p| &p.dir != project_dir);
        self.delete_error = None;
        self.status_notice = Some(notice);
        self.refresh_projects(window, cx);
        cx.notify();
    }

    fn guard_if_interviewing(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if self.stage != WorkspaceStage::Interviewing {
            action(self, window, cx);
            return;
        }
        let detail = if self.is_generating {
            "A Copilot design turn is currently running. Leaving now will cancel it and discard the current in-memory Q&A transcript (saved Markdown files on disk are kept)."
        } else {
            "You have an in-progress Q&A interview. You can Save & Pause to write your progress as an Active draft, or discard the current in-memory Q&A transcript."
        };
        self.open_leave_interview_modal(
            "Discard & Leave",
            detail.to_string(),
            window,
            cx,
            move |this, window, cx| {
                this.stop_active_session_only(cx);
                action(this, window, cx);
            },
        );
    }

    pub(super) fn return_to_landing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.guard_if_interviewing(window, cx, |this, window, cx| {
            let _ = this.flush_pending_autosave(cx);
            this.stop_active_session_only(cx);
            this.screen = ViewScreen::Landing;
            this.active_project = None;
            this.doc_view_mode = DocViewMode::Rendered;
            this.doc_markdown.clear();
            this.doc_last_saved.clear();
            this.doc_load_error = None;
            this.autosave_state = AutosaveState::Idle;
            this.autosave_generation = this.autosave_generation.wrapping_add(1);
            this.last_agent_doc_snapshot = None;
            this.editor_selection_lines = None;
            this.attached_refine_lines = None;
            this.doc_editor
                .update(cx, |editor, cx| editor.set_value("", window, cx));
            this.is_refining = false;
            this.validation_error = None;
            this.status_notice = None;
            this.delete_error = None;
            this.refresh_projects(window, cx);
            cx.notify();
        });
    }

    pub(super) fn select_target(
        &mut self,
        target: SelectedTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selected_target == target && self.stage == WorkspaceStage::Viewing {
            return;
        }
        self.guard_if_interviewing(window, cx, move |this, window, cx| {
            let _ = this.flush_pending_autosave(cx);
            if this.active_session.is_some() {
                this.stop_active_session_only(cx);
            }
            this.selected_target = target.clone();
            this.stage = WorkspaceStage::Viewing;
            this.is_refining = false;
            this.validation_error = None;
            this.status_notice = None;
            this.copy_feedback.reset();
            this.last_agent_doc_snapshot = None;
            this.editor_selection_lines = None;
            this.attached_refine_lines = None;
            this.area_extra_context_input
                .update(cx, |input, cx| input.set_value("", window, cx));
            this.refinement_input
                .update(cx, |input, cx| input.set_value("", window, cx));
            if matches!(target, SelectedTarget::NewAreaForm) {
                this.new_area_title_input
                    .update(cx, |input, cx| input.set_value("", window, cx));
                this.new_area_context_input
                    .update(cx, |input, cx| input.set_value("", window, cx));
            }
            this.load_selected_document(window, cx);
        });
    }

    pub(super) fn toggle_area_finalized(&mut self, area_id: &str, cx: &mut Context<Self>) {
        let Some(project) = self.active_project.as_mut() else {
            return;
        };
        let Some(current) = project
            .metadata
            .areas
            .iter()
            .find(|a| a.id == area_id)
            .map(|a| a.status)
        else {
            return;
        };
        let next = match current {
            AreaStatus::Finalized => AreaStatus::Drafted,
            AreaStatus::Planned | AreaStatus::Active | AreaStatus::Drafted => AreaStatus::Finalized,
        };
        if let Err(err) = set_area_status(project, area_id, next) {
            self.validation_error = Some(err.to_string());
        } else {
            self.validation_error = None;
        }
        cx.notify();
    }

    pub(super) fn mark_area_drafted(&mut self, area_id: &str, cx: &mut Context<Self>) {
        let Some(project) = self.active_project.as_mut() else {
            return;
        };
        if let Err(err) = set_area_status(project, area_id, AreaStatus::Drafted) {
            self.validation_error = Some(err.to_string());
        } else {
            self.validation_error = None;
        }
        cx.notify();
    }

    pub(super) fn mark_ground_rules_ready(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(project) = self.active_project.as_mut() else {
            return;
        };
        if let Err(err) =
            reconcile_ground_rules_with_status(project, &[], None, GroundRulesStatus::Completed)
        {
            self.validation_error = Some(err.to_string());
        } else {
            self.validation_error = None;
            self.status_notice = Some("Overview & Ground Rules marked Ready.".to_string());
            self.refresh_projects(window, cx);
        }
        cx.notify();
    }
}
