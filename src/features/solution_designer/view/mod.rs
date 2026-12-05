mod doc_actions;
mod doc_editor_pane;
mod doc_views;
mod interview_pane;
mod landing_screen;
mod modals;
mod project_actions;
mod session_actions;
mod session_stream;
mod state;
mod workspace_screen;

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::component::input::{EditorState, InputEvent, InputState, TextareaState};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, ScrollHandle,
    Styled as _, Subscription, Window, div,
};

use crate::app_state::{ActiveView, AppState};
use crate::features::solution_designer::prompts::LineSelection;
use crate::features::solution_designer::service::SolutionDesignerService;
use crate::features::solution_designer::storage::LoadedProject;
use crate::infrastructure::copilot::CopilotService;
use crate::types::{AppSettings, CopilotUsage};
use crate::ui::components::{
    CopyFeedbackState, ModelDropdown, ModelDropdownEvent, ModelDropdownMode, new_chat_input_state,
    normalize_default_model, render_tool_guide_button, render_tool_header,
    render_tool_reset_button, should_submit_chat_input,
};

use state::{
    ActiveSessionContext, AutosaveState, DocViewMode, FeedItem, RetryableTurn, SelectedTarget,
    TurnRollbackSnapshot, ViewScreen, WorkspaceStage, line_selection_from_rope,
};

gpui_kit::actions!(solution_designer, [AttachSelectionToRefine]);

pub struct SolutionDesignerView {
    app_state: Entity<AppState>,
    service: Arc<SolutionDesignerService>,
    screen: ViewScreen,

    // Landing screen state
    project_name_input: Entity<InputState>,
    initial_context_input: Entity<TextareaState>,
    projects: Vec<LoadedProject>,
    projects_loading: bool,
    projects_error: Option<String>,
    deleting_project_dir: Option<PathBuf>,
    delete_error: Option<String>,
    last_synced_base_dir: Option<PathBuf>,

    // Model selection
    model_dropdown: Entity<ModelDropdown>,
    selected_model: String,
    user_overrode_model: bool,

    // Workspace state
    active_project: Option<LoadedProject>,
    selected_target: SelectedTarget,
    stage: WorkspaceStage,
    active_session: Option<ActiveSessionContext>,
    just_completed_ground_rules: bool,

    // New area & per-area context inputs
    new_area_title_input: Entity<InputState>,
    new_area_context_input: Entity<TextareaState>,
    area_extra_context_input: Entity<TextareaState>,

    // Document viewing, editing & refinement
    doc_view_mode: DocViewMode,
    doc_markdown: String,
    doc_last_saved: String,
    doc_editor: Entity<EditorState>,
    doc_version: usize,
    doc_load_error: Option<String>,
    autosave_state: AutosaveState,
    autosave_generation: u64,
    last_agent_doc_snapshot: Option<String>,
    editor_selection_lines: Option<LineSelection>,
    attached_refine_lines: Option<LineSelection>,
    is_refining: bool,
    refinement_input: Entity<TextareaState>,
    copy_feedback: CopyFeedbackState,

    // Interview / Q&A stream state
    is_generating: bool,
    is_waiting_for_user: bool,
    pending_pause_save: bool,
    close_session_after_turn: bool,
    session_run_id: u64,
    feed: Vec<FeedItem>,
    next_feed_uid: usize,
    feed_scroll_handle: ScrollHandle,
    current_suggestions: Vec<String>,
    reply_input: Entity<TextareaState>,
    cumulative_usage: Option<CopilotUsage>,
    active_db_session_id: Option<i64>,
    last_retry_turn: Option<RetryableTurn>,

    validation_error: Option<String>,
    status_notice: Option<String>,
    pending_turn_rollback: Option<TurnRollbackSnapshot>,
    _subscriptions: Vec<Subscription>,
}

impl SolutionDesignerView {
    pub fn new(
        app_state: Entity<AppState>,
        initial_settings: &AppSettings,
        copilot_service: Arc<CopilotService>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let service = Arc::new(SolutionDesignerService::new(copilot_service));
        let initial_model = normalize_default_model(&initial_settings.copilot_model);
        let initial_base_dir = initial_settings.solution_design_base_dir.clone();

        let project_name_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("e.g., Payments Ledger v2"));
        let initial_context_input = cx.new(|cx| {
            TextareaState::new(window, cx).placeholder(
                "Describe the problem, goals, constraints, target scale, and key stakeholders...",
            )
        });
        let new_area_title_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("e.g., Notification Delivery Pipeline")
        });
        let new_area_context_input = cx.new(|cx| {
            TextareaState::new(window, cx).placeholder(
                "Optional: specific focus, constraints, or questions to explore for this area...",
            )
        });
        let area_extra_context_input = cx.new(|cx| {
            TextareaState::new(window, cx).placeholder(
                "Optional: additional context or constraints to guide this area's design session...",
            )
        });
        let reply_input = cx.new(|cx| {
            new_chat_input_state(
                "Type your answer (or 'proceed') and press Enter...",
                window,
                cx,
            )
        });
        let refinement_input = cx.new(|cx| {
            TextareaState::new(window, cx).placeholder(
                "Describe what to revise or expand (e.g., 'Add a failover diagram' or 'Clarify tenant isolation')...",
            )
        });
        let doc_editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .auto_close(false)
                .soft_wrap(true)
                .searchable(true)
                .placeholder("Write Markdown here...")
        });

        let model_dropdown = cx.new(|cx| {
            ModelDropdown::new(
                app_state.clone(),
                initial_model.clone(),
                Vec::new(),
                ModelDropdownMode::ToolOverride,
                window,
                cx,
            )
        });

        let state_sub = cx.observe_in(&app_state, window, |this, app_state, window, cx| {
            let (default_model, base_dir) = {
                let settings = &app_state.read(cx).settings;
                (
                    normalize_default_model(&settings.copilot_model),
                    settings.solution_design_base_dir.clone(),
                )
            };
            if !this.user_overrode_model && default_model != this.selected_model {
                this.selected_model = default_model.clone();
                this.model_dropdown.update(cx, |dd, cx| {
                    dd.set_selected_model(default_model, window, cx);
                });
            }
            if base_dir != this.last_synced_base_dir {
                this.last_synced_base_dir = base_dir.clone();
                this.delete_error = None;
                this.refresh_projects_for_dir(base_dir, window, cx);
            }
            cx.notify();
        });

        let model_sub = cx.subscribe(&model_dropdown, |this, _, event, cx| {
            let ModelDropdownEvent::Changed(model_id) = event;
            this.selected_model = model_id.clone();
            this.user_overrode_model = true;
            cx.notify();
        });

        let project_name_sub = cx.subscribe(&project_name_input, |this, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                if this.screen == ViewScreen::Landing && this.validation_error.is_some() {
                    this.validation_error = None;
                }
                cx.notify();
            }
        });
        let initial_ctx_sub = cx.subscribe(&initial_context_input, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let new_area_title_sub = cx.subscribe(&new_area_title_input, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let new_area_ctx_sub = cx.subscribe(&new_area_context_input, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let area_extra_sub = cx.subscribe(&area_extra_context_input, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let reply_sub = cx.subscribe_in(&reply_input, window, |this, _, event, window, cx| {
            if should_submit_chat_input(event) {
                this.submit_reply_input(window, cx);
            } else if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let refine_sub = cx.subscribe(&refinement_input, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let doc_editor_sub = cx.subscribe(&doc_editor, |this, _, event, cx| match event {
            InputEvent::Change => this.handle_doc_editor_change(cx),
            InputEvent::Blur => this.handle_doc_editor_blur(cx),
            _ => {}
        });
        let doc_editor_obs = cx.observe(&doc_editor, |this, editor, cx| {
            let next = {
                let ed = editor.read(cx);
                line_selection_from_rope(ed.text(), ed.selected_range())
            };
            if next != this.editor_selection_lines {
                this.editor_selection_lines = next;
                cx.notify();
            }
        });

        let mut view = Self {
            app_state,
            service,
            screen: ViewScreen::Landing,
            project_name_input,
            initial_context_input,
            projects: Vec::new(),
            projects_loading: false,
            projects_error: None,
            deleting_project_dir: None,
            delete_error: None,
            last_synced_base_dir: initial_base_dir.clone(),
            model_dropdown,
            selected_model: initial_model,
            user_overrode_model: false,
            active_project: None,
            selected_target: SelectedTarget::Readme,
            stage: WorkspaceStage::Viewing,
            active_session: None,
            just_completed_ground_rules: false,
            new_area_title_input,
            new_area_context_input,
            area_extra_context_input,
            doc_view_mode: DocViewMode::Rendered,
            doc_markdown: String::new(),
            doc_last_saved: String::new(),
            doc_editor,
            doc_version: 0,
            doc_load_error: None,
            autosave_state: AutosaveState::Idle,
            autosave_generation: 0,
            last_agent_doc_snapshot: None,
            editor_selection_lines: None,
            attached_refine_lines: None,
            is_refining: false,
            refinement_input,
            copy_feedback: CopyFeedbackState::default(),
            is_generating: false,
            is_waiting_for_user: false,
            pending_pause_save: false,
            close_session_after_turn: false,
            session_run_id: 0,
            feed: Vec::new(),
            next_feed_uid: 1,
            feed_scroll_handle: ScrollHandle::new(),
            current_suggestions: Vec::new(),
            reply_input,
            cumulative_usage: None,
            active_db_session_id: None,
            last_retry_turn: None,
            validation_error: None,
            status_notice: None,
            pending_turn_rollback: None,
            _subscriptions: vec![
                state_sub,
                model_sub,
                project_name_sub,
                initial_ctx_sub,
                new_area_title_sub,
                new_area_ctx_sub,
                area_extra_sub,
                reply_sub,
                refine_sub,
                doc_editor_sub,
                doc_editor_obs,
            ],
        };

        view.refresh_projects_for_dir(initial_base_dir, window, cx);
        view
    }
}

impl Render for SolutionDesignerView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bg = cx.theme().background;
        let reset_state = self.reset_state();
        let view_for_reset = cx.entity();
        let reset_btn = (!reset_state.is_clean()).then(|| {
            render_tool_reset_button("sd-header-reset", reset_state, move |window, cx| {
                view_for_reset.update(cx, |this, cx| {
                    this.request_reset(window, cx);
                });
            })
            .into_any_element()
        });
        let guide_btn = render_tool_guide_button(
            "sd-header-guide",
            ActiveView::SolutionDesigner,
            self.app_state.clone(),
        );
        let right_actions = (reset_btn.is_some() || guide_btn.is_some()).then(|| {
            h_flex()
                .items_center()
                .gap_2()
                .children(reset_btn)
                .children(guide_btn)
                .into_any_element()
        });

        v_flex()
            .size_full()
            .bg(bg)
            .child(render_tool_header(
                ActiveView::SolutionDesigner,
                right_actions,
                cx,
            ))
            .child(div().flex_1().min_h_0().w_full().child(match self.screen {
                ViewScreen::Landing => self.render_landing_screen(cx),
                ViewScreen::Workspace => self.render_workspace_screen(cx),
            }))
    }
}
