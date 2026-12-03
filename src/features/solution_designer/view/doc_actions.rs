use std::time::Duration;

use gpui_kit::{Context, Window};

use crate::features::solution_designer::storage::{
    AreaStatus, GroundRulesStatus, LoadedProject, README_FILE_NAME, read_project_file,
    touch_project_document, write_project_file,
};
use crate::ui::components::copy_text_with_feedback;

use super::SolutionDesignerView;
use super::state::{
    AUTOSAVE_DEBOUNCE_MS, AutosaveState, DocViewMode, SelectedTarget, WorkspaceStage,
    line_selection_from_rope,
};

impl SolutionDesignerView {
    pub(super) fn selected_document_file(&self, project: &LoadedProject) -> Option<String> {
        match &self.selected_target {
            SelectedTarget::Readme => Some(README_FILE_NAME.to_string()),
            SelectedTarget::Area(area_id) => project
                .metadata
                .areas
                .iter()
                .find(|a| a.id == *area_id)
                .map(|a| a.file.clone()),
            SelectedTarget::NewAreaForm => None,
        }
    }

    pub(super) fn has_unsaved_doc_changes(&self) -> bool {
        self.doc_markdown != self.doc_last_saved
    }

    pub(super) fn load_selected_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.autosave_generation = self.autosave_generation.wrapping_add(1);
        self.autosave_state = AutosaveState::Idle;
        self.editor_selection_lines = None;
        self.attached_refine_lines = None;

        let Some(project) = self.active_project.as_ref() else {
            self.doc_markdown.clear();
            self.doc_last_saved.clear();
            self.doc_load_error = None;
            self.doc_editor
                .update(cx, |editor, cx| editor.set_value("", window, cx));
            return;
        };

        let Some(file) = self.selected_document_file(project) else {
            self.doc_markdown.clear();
            self.doc_last_saved.clear();
            self.doc_load_error = None;
            self.doc_version = self.doc_version.wrapping_add(1);
            self.doc_editor
                .update(cx, |editor, cx| editor.set_value("", window, cx));
            cx.notify();
            return;
        };

        match read_project_file(&project.dir, &file) {
            Ok(content) => {
                self.doc_markdown = content.clone();
                self.doc_last_saved = content.clone();
                self.doc_load_error = None;
                self.doc_editor
                    .update(cx, |editor, cx| editor.set_value(content, window, cx));
            }
            Err(err) => {
                self.doc_markdown.clear();
                self.doc_last_saved.clear();
                self.doc_load_error = Some(err.to_string());
                self.doc_editor
                    .update(cx, |editor, cx| editor.set_value("", window, cx));
            }
        }
        self.doc_version = self.doc_version.wrapping_add(1);
        cx.notify();
    }

    pub(super) fn handle_doc_editor_change(&mut self, cx: &mut Context<Self>) {
        if self.stage != WorkspaceStage::Viewing
            || matches!(self.selected_target, SelectedTarget::NewAreaForm)
            || self.active_project.is_none()
        {
            return;
        }

        let next = self.doc_editor.read(cx).value().to_string();
        if next == self.doc_markdown {
            return;
        }

        self.doc_markdown = next;
        self.autosave_generation = self.autosave_generation.wrapping_add(1);

        if self.doc_markdown == self.doc_last_saved {
            self.autosave_state = if self.autosave_state == AutosaveState::Idle {
                AutosaveState::Idle
            } else {
                AutosaveState::Saved
            };
            cx.notify();
            return;
        }

        self.autosave_state = AutosaveState::Saving;
        let autosave_gen = self.autosave_generation;
        let view = cx.entity();
        cx.spawn(async move |_, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(AUTOSAVE_DEBOUNCE_MS))
                .await;
            view.update(cx, |this, cx| {
                if this.autosave_generation == autosave_gen {
                    let _ = this.flush_pending_autosave(cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn handle_doc_editor_blur(&mut self, cx: &mut Context<Self>) {
        if self.stage == WorkspaceStage::Viewing && self.has_unsaved_doc_changes() {
            let _ = self.flush_pending_autosave(cx);
        }
    }

    pub(super) fn flush_pending_autosave(&mut self, cx: &mut Context<Self>) -> anyhow::Result<bool> {
        self.autosave_generation = self.autosave_generation.wrapping_add(1);
        let Some((project_dir, file)) = self
            .active_project
            .as_ref()
            .and_then(|p| self.selected_document_file(p).map(|f| (p.dir.clone(), f)))
        else {
            return Ok(false);
        };

        if !self.has_unsaved_doc_changes() && self.autosave_state != AutosaveState::Error {
            if self.autosave_state == AutosaveState::Saving {
                self.autosave_state = AutosaveState::Saved;
                cx.notify();
            }
            return Ok(false);
        }

        match write_project_file(&project_dir, &file, &self.doc_markdown) {
            Ok(()) => {
                self.doc_last_saved = self.doc_markdown.clone();
                self.doc_load_error = None;
                self.doc_version = self.doc_version.wrapping_add(1);
                self.autosave_state = AutosaveState::Saved;
                if self
                    .validation_error
                    .as_deref()
                    .is_some_and(|e| e.starts_with("Failed to autosave "))
                {
                    self.validation_error = None;
                }
                if let Some(project) = self.active_project.as_mut()
                    && let Err(err) = touch_project_document(project, &file)
                {
                    eprintln!(
                        "Warning: failed to update .stitch.json timestamp for {file}: {err}"
                    );
                }
                cx.notify();
                Ok(true)
            }
            Err(err) => {
                self.autosave_state = AutosaveState::Error;
                self.validation_error = Some(format!("Failed to autosave {file}: {err}"));
                cx.notify();
                Err(err)
            }
        }
    }

    pub(super) fn set_doc_view_mode(
        &mut self,
        mode: DocViewMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.doc_view_mode == mode {
            return;
        }
        match mode {
            DocViewMode::Rendered => {
                let _ = self.flush_pending_autosave(cx);
                self.doc_version = self.doc_version.wrapping_add(1);
                self.doc_view_mode = DocViewMode::Rendered;
            }
            DocViewMode::Code => {
                let needs_sync =
                    self.doc_editor.read(cx).value().as_ref() != self.doc_markdown.as_str();
                if needs_sync {
                    let current = self.doc_markdown.clone();
                    self.doc_editor
                        .update(cx, |editor, cx| editor.set_value(current, window, cx));
                }
                self.doc_view_mode = DocViewMode::Code;
                self.doc_editor
                    .update(cx, |editor, cx| editor.focus(window, cx));
            }
        }
        cx.notify();
    }

    pub(super) fn can_refine_selected_target(&self) -> bool {
        let Some(project) = self.active_project.as_ref() else {
            return false;
        };
        match &self.selected_target {
            SelectedTarget::Readme => {
                project.metadata.effective_ground_rules_status() != GroundRulesStatus::Pending
                    || !self.doc_markdown.trim().is_empty()
            }
            SelectedTarget::Area(area_id) => project
                .metadata
                .areas
                .iter()
                .find(|a| a.id == *area_id)
                .is_some_and(|a| a.status != AreaStatus::Planned),
            SelectedTarget::NewAreaForm => false,
        }
    }

    pub(super) fn attach_editor_selection_to_refine(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.stage != WorkspaceStage::Viewing
            || self.doc_view_mode != DocViewMode::Code
            || !self.can_refine_selected_target()
        {
            return;
        }
        let sel = {
            let ed = self.doc_editor.read(cx);
            line_selection_from_rope(ed.text(), ed.selected_range())
        }
        .or(self.editor_selection_lines);

        let Some(sel) = sel else {
            return;
        };

        self.attached_refine_lines = Some(sel);
        self.is_refining = true;
        self.refinement_input
            .update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    pub(super) fn copy_doc(&mut self, cx: &mut Context<Self>) {
        if self.doc_markdown.trim().is_empty() {
            return;
        }
        let text = self.doc_markdown.clone();
        let mut copy_feedback = self.copy_feedback;
        copy_text_with_feedback(text, &mut copy_feedback, cx, |this| &mut this.copy_feedback);
        self.copy_feedback = copy_feedback;
    }
}
