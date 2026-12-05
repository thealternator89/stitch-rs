mod canvas_actions;
mod chat_panel;
mod diagram_panel;
mod session_actions;
mod start_screen;
mod state;

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::{ActiveTheme as _, ThemeMode as UiThemeMode, h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Image, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, Render, ScrollHandle, Styled as _, Subscription,
    Window, div, px,
};

use crate::app_state::{ActiveView, AppState};
use crate::features::diagram_builder::history::DiagramHistory;
use crate::features::diagram_builder::renderer::{DiagramTheme, RenderedDiagram};
use crate::features::diagram_builder::service::DiagramBuilderService;
use crate::infrastructure::copilot::CopilotService;
use crate::infrastructure::runtime::runtime;
use crate::types::{AppSettings, CopilotUsage};
use crate::ui::components::{
    ModelDropdown, ModelDropdownEvent, ModelDropdownMode, ResetState, new_chat_input_state,
    normalize_default_model, open_reset_confirm_modal, render_tool_guide_button,
    render_tool_header, render_tool_reset_button, should_submit_chat_input,
};

use state::{
    DiagramPanelMode, FailedValidation, FeedItem, OpenMenu, RetryableTurn, TOOL_NAME,
    TurnRollbackSnapshot, ViewScreen,
};

pub struct DiagramBuilderView {
    app_state: Entity<AppState>,
    service: Arc<DiagramBuilderService>,
    root_focus_handle: FocusHandle,

    // Start screen inputs
    description_input: Entity<TextareaState>,
    project_dir_input: Entity<InputState>,
    model_dropdown: Entity<ModelDropdown>,
    selected_model: String,
    user_overrode_model: bool,

    // Workspace state
    screen: ViewScreen,
    panel_mode: DiagramPanelMode,
    diagram_theme: DiagramTheme,
    user_overrode_diagram_theme: bool,
    history: DiagramHistory,
    rendered_diagram: Option<RenderedDiagram>,
    rendered_image: Option<Arc<Image>>,
    render_generation: u64,

    // Viewport pan & zoom
    zoom: f32,
    fit_to_view: bool,
    pan_x: f32,
    pan_y: f32,
    is_panning: bool,
    last_pan_pos: Option<(f32, f32)>,

    // Chat & status feed (one-sided)
    feed: Vec<FeedItem>,
    feed_scroll_handle: ScrollHandle,
    change_input: Entity<TextareaState>,

    // Async turn tracking
    is_generating: bool,
    session_run_id: u64,
    active_project_dir: Option<PathBuf>,
    active_description: String,
    cumulative_usage: Option<CopilotUsage>,
    active_db_session_id: Option<i64>,
    last_retry_turn: Option<RetryableTurn>,
    pending_turn_rollback: Option<TurnRollbackSnapshot>,

    // Validation failure banner
    failed_validation: Option<FailedValidation>,
    showing_broken_source: bool,

    // Toolbar menus & feedback
    open_menu: Option<OpenMenu>,
    feedback_notice: Option<Result<String, String>>,
    feedback_generation: u64,
    validation_error: Option<String>,
    status_notice: Option<String>,

    _subscriptions: Vec<Subscription>,
}

impl DiagramBuilderView {
    pub fn new(
        app_state: Entity<AppState>,
        initial_settings: &AppSettings,
        copilot_service: Arc<CopilotService>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let service = Arc::new(DiagramBuilderService::new(copilot_service));
        let initial_model = normalize_default_model(&initial_settings.copilot_model);
        let initial_diagram_theme =
            DiagramTheme::from_dark(matches!(cx.theme().mode, UiThemeMode::Dark));

        let description_input = cx.new(|cx| {
            TextareaState::new(window, cx).placeholder(
                "Describe the architecture, sequence flow, state machine, or ER diagram you want to build...",
            )
        });
        let project_dir_input = cx
            .new(|cx| InputState::new(window, cx).placeholder("/path/to/local/project (optional)"));
        let change_input =
            cx.new(|cx| new_chat_input_state("Describe a change and press Enter...", window, cx));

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
            let default_model = normalize_default_model(&app_state.read(cx).settings.copilot_model);
            if !this.user_overrode_model && default_model != this.selected_model {
                this.selected_model = default_model.clone();
                this.model_dropdown.update(cx, |dd, cx| {
                    dd.set_selected_model(default_model, window, cx);
                });
            }

            let app_diagram_theme =
                DiagramTheme::from_dark(matches!(cx.theme().mode, UiThemeMode::Dark));
            if !this.user_overrode_diagram_theme && app_diagram_theme != this.diagram_theme {
                this.diagram_theme = app_diagram_theme;
                this.rerender_active_snapshot(window, cx);
            }
            cx.notify();
        });

        let model_sub = cx.subscribe(&model_dropdown, |this, _, event, cx| {
            let ModelDropdownEvent::Changed(model_id) = event;
            this.selected_model = model_id.clone();
            this.user_overrode_model = true;
            cx.notify();
        });

        let desc_sub = cx.subscribe(&description_input, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });

        let dir_sub = cx.subscribe(&project_dir_input, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });

        let change_sub = cx.subscribe_in(&change_input, window, |this, _, event, window, cx| {
            if should_submit_chat_input(event) {
                this.submit_change_input(window, cx);
            } else if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });

        Self {
            app_state,
            service,
            root_focus_handle: cx.focus_handle(),
            description_input,
            project_dir_input,
            model_dropdown,
            selected_model: initial_model,
            user_overrode_model: false,
            screen: ViewScreen::Start,
            panel_mode: DiagramPanelMode::Diagram,
            diagram_theme: initial_diagram_theme,
            user_overrode_diagram_theme: false,
            history: DiagramHistory::new(),
            rendered_diagram: None,
            rendered_image: None,
            render_generation: 0,
            zoom: 1.0,
            fit_to_view: true,
            pan_x: 0.0,
            pan_y: 0.0,
            is_panning: false,
            last_pan_pos: None,
            feed: Vec::new(),
            feed_scroll_handle: ScrollHandle::new(),
            change_input,
            is_generating: false,
            session_run_id: 0,
            active_project_dir: None,
            active_description: String::new(),
            cumulative_usage: None,
            active_db_session_id: None,
            last_retry_turn: None,
            pending_turn_rollback: None,
            failed_validation: None,
            showing_broken_source: false,
            open_menu: None,
            feedback_notice: None,
            feedback_generation: 0,
            validation_error: None,
            status_notice: None,
            _subscriptions: vec![state_sub, model_sub, desc_sub, dir_sub, change_sub],
        }
    }

    fn reset_state(&self, cx: &App) -> ResetState {
        if self.is_generating {
            return ResetState::NeedsConfirmation { is_running: true };
        }
        if self.screen == ViewScreen::Workspace || !self.history.is_empty() || !self.feed.is_empty()
        {
            return ResetState::NeedsConfirmation { is_running: false };
        }
        let has_dirty_inputs = !self.description_input.read(cx).value().trim().is_empty()
            || !self.project_dir_input.read(cx).value().trim().is_empty()
            || self.user_overrode_model
            || self.validation_error.is_some()
            || self.status_notice.is_some();
        if has_dirty_inputs {
            ResetState::DirtyInputsOnly
        } else {
            ResetState::Clean
        }
    }

    fn request_reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.reset_state(cx) {
            ResetState::Clean => {}
            ResetState::DirtyInputsOnly => self.reset(window, cx),
            ResetState::NeedsConfirmation { is_running } => {
                let view = cx.entity();
                let detail = if is_running {
                    "This will cancel the active Copilot diagram session and clear all diagram history and inputs."
                } else {
                    "This will end the current diagram session and clear the diagram, undo history, and chat log."
                };
                open_reset_confirm_modal(
                    TOOL_NAME,
                    is_running,
                    detail,
                    move |window, cx| {
                        view.update(cx, |this, cx| {
                            this.reset(window, cx);
                        });
                    },
                    window,
                    cx,
                );
            }
        }
    }

    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.session_run_id = self.session_run_id.wrapping_add(1);
        self.render_generation = self.render_generation.wrapping_add(1);
        self.feedback_generation = self.feedback_generation.wrapping_add(1);
        let service = Arc::clone(&self.service);
        runtime().spawn(async move {
            service.stop().await;
        });

        self.screen = ViewScreen::Start;
        self.panel_mode = DiagramPanelMode::Diagram;
        self.is_generating = false;
        self.history.clear();
        self.rendered_diagram = None;
        self.rendered_image = None;
        self.zoom = 1.0;
        self.fit_to_view = true;
        self.pan_x = 0.0;
        self.pan_y = 0.0;
        self.is_panning = false;
        self.last_pan_pos = None;
        self.feed.clear();
        self.active_project_dir = None;
        self.active_description.clear();
        self.cumulative_usage = None;
        self.active_db_session_id = None;
        self.last_retry_turn = None;
        self.pending_turn_rollback = None;
        self.failed_validation = None;
        self.showing_broken_source = false;
        self.open_menu = None;
        self.feedback_notice = None;
        self.validation_error = None;
        self.status_notice = None;

        self.description_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.project_dir_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.change_input
            .update(cx, |input, cx| input.set_value("", window, cx));

        let default_model =
            normalize_default_model(&self.app_state.read(cx).settings.copilot_model);
        self.user_overrode_model = false;
        self.selected_model = default_model.clone();
        self.model_dropdown.update(cx, |dd, cx| {
            dd.set_selected_model(default_model, window, cx);
        });

        self.user_overrode_diagram_theme = false;
        self.diagram_theme = DiagramTheme::from_dark(matches!(cx.theme().mode, UiThemeMode::Dark));

        self.set_task(None, cx);
        cx.notify();
    }
}

impl Render for DiagramBuilderView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let reset_state = self.reset_state(cx);
        let view_for_reset = cx.entity();

        let reset_btn =
            render_tool_reset_button("diagram-header-reset", reset_state, move |window, cx| {
                view_for_reset.update(cx, |this, cx| {
                    this.request_reset(window, cx);
                });
            })
            .into_any_element();
        let guide_btn = render_tool_guide_button(
            "diagram-header-guide",
            ActiveView::DiagramBuilder,
            self.app_state.clone(),
        );
        let right_actions = h_flex()
            .items_center()
            .gap_2()
            .child(reset_btn)
            .children(guide_btn)
            .into_any_element();

        v_flex()
            .id("diagram-builder-root")
            .track_focus(&self.root_focus_handle)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.handle_workspace_key_down(event, window, cx);
            }))
            .size_full()
            .bg(theme.background)
            .child(render_tool_header(
                ActiveView::DiagramBuilder,
                Some(right_actions),
                cx,
            ))
            .child(
                div().flex_1().min_h_0().w_full().child(match self.screen {
                    ViewScreen::Start => self.render_start_screen(cx),
                    ViewScreen::Workspace => h_resizable("diagram-builder-split")
                        .child(resizable_panel().child(self.render_diagram_panel(&theme, cx)))
                        .child(
                            resizable_panel()
                                .size(px(360.))
                                .size_range(px(280.)..px(540.))
                                .child(self.render_chat_panel(&theme, cx)),
                        )
                        .into_any_element(),
                }),
            )
    }
}
