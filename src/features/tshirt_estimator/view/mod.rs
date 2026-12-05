mod actions;
mod panels;
mod state;

use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, ScrollHandle,
    Styled as _, Subscription, Window, div,
};

use crate::app_state::{ActiveView, AppState};
use crate::features::tshirt_estimator::service::ActiveEstimationHandle;
use crate::ui::components::{
    CopyFeedbackState, ModelDropdown, ModelDropdownEvent, ModelDropdownMode, ResetState,
    normalize_default_model, open_reset_confirm_modal, render_tool_guide_button,
    render_tool_header, render_tool_reset_button,
};

use state::EstimatorStage;

pub struct TShirtEstimatorView {
    app_state: Entity<AppState>,
    description_input: Entity<TextareaState>,
    repo_path_input: Entity<InputState>,
    branch_input: Entity<InputState>,
    model_dropdown: Entity<ModelDropdown>,
    selected_model: String,
    user_overrode_model: bool,
    stage: EstimatorStage,
    validation_error: Option<String>,
    status_notice: Option<String>,
    status_logs: Vec<String>,
    logs_expanded: bool,
    context_expanded: bool,
    is_cancelling: bool,
    copy_feedback: CopyFeedbackState,
    estimation_gen: u64,
    active_handle: Option<ActiveEstimationHandle>,
    terminal_scroll_handle: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl TShirtEstimatorView {
    pub fn new(
        app_state: Entity<AppState>,
        initial_model: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let initial_model = normalize_default_model(&initial_model);

        let description_input = cx.new(|cx| {
            TextareaState::new(window, cx).placeholder(
                "Describe the feature, bug fix, or refactoring you want to estimate...",
            )
        });

        let repo_path_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("/path/to/local/repository"));

        let branch_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("develop")
                .default_value("develop")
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
            if !this.user_overrode_model {
                let default_model =
                    normalize_default_model(&app_state.read(cx).settings.copilot_model);
                if default_model != this.selected_model {
                    this.selected_model = default_model.clone();
                    this.model_dropdown.update(cx, |dd, cx| {
                        dd.set_selected_model(default_model, window, cx);
                    });
                }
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
        let repo_sub = cx.subscribe(&repo_path_input, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let branch_sub = cx.subscribe(&branch_input, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });

        Self {
            app_state,
            description_input,
            repo_path_input,
            branch_input,
            model_dropdown,
            selected_model: initial_model,
            user_overrode_model: false,
            stage: EstimatorStage::Idle,
            validation_error: None,
            status_notice: None,
            status_logs: Vec::new(),
            logs_expanded: false,
            context_expanded: false,
            is_cancelling: false,
            copy_feedback: CopyFeedbackState::default(),
            estimation_gen: 0,
            active_handle: None,
            terminal_scroll_handle: ScrollHandle::new(),
            _subscriptions: vec![state_sub, model_sub, desc_sub, repo_sub, branch_sub],
        }
    }

    fn reset_state(&self, cx: &App) -> ResetState {
        match self.stage {
            EstimatorStage::Estimating => ResetState::NeedsConfirmation { is_running: true },
            EstimatorStage::Completed(_) => ResetState::NeedsConfirmation { is_running: false },
            EstimatorStage::Idle | EstimatorStage::Error(_) => {
                let has_dirty_inputs = !self.description_input.read(cx).value().trim().is_empty()
                    || !self.repo_path_input.read(cx).value().trim().is_empty()
                    || self.branch_input.read(cx).value().trim() != "develop"
                    || self.user_overrode_model
                    || matches!(self.stage, EstimatorStage::Error(_))
                    || self.validation_error.is_some()
                    || self.status_notice.is_some()
                    || !self.status_logs.is_empty();
                if has_dirty_inputs {
                    ResetState::DirtyInputsOnly
                } else {
                    ResetState::Clean
                }
            }
        }
    }

    fn request_reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.reset_state(cx) {
            ResetState::Clean => {}
            ResetState::DirtyInputsOnly => self.reset(window, cx),
            ResetState::NeedsConfirmation { is_running } => {
                let view = cx.entity();
                let detail = if is_running {
                    "This will cancel the running estimation, clean up any temporary worktree, and clear all inputs and logs."
                } else {
                    "This will clear the current estimation result, activity log, and all form inputs."
                };
                open_reset_confirm_modal(
                    "T-Shirt Estimator",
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
        self.estimation_gen = self.estimation_gen.wrapping_add(1);
        self.copy_feedback.reset();
        if let Some(handle) = self.active_handle.take() {
            handle.cancel();
        }
        self.description_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.repo_path_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.branch_input
            .update(cx, |input, cx| input.set_value("develop", window, cx));

        let default_model =
            normalize_default_model(&self.app_state.read(cx).settings.copilot_model);
        self.user_overrode_model = false;
        self.selected_model = default_model.clone();
        self.model_dropdown.update(cx, |dd, cx| {
            dd.set_selected_model(default_model, window, cx);
        });

        self.stage = EstimatorStage::Idle;
        self.validation_error = None;
        self.status_notice = None;
        self.status_logs.clear();
        self.logs_expanded = false;
        self.context_expanded = false;
        self.is_cancelling = false;
        self.app_state.update(cx, |state, cx| {
            state.set_task_status(ActiveView::TShirtEstimator, None);
            cx.notify();
        });
        cx.notify();
    }
}

impl Render for TShirtEstimatorView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let bg = theme.background;
        let fg = theme.foreground;
        let reset_state = self.reset_state(cx);
        let view_for_reset = cx.entity();

        let reset_btn =
            render_tool_reset_button("tshirt-header-reset", reset_state, move |window, cx| {
                view_for_reset.update(cx, |this, cx| {
                    this.request_reset(window, cx);
                });
            })
            .into_any_element();
        let guide_btn = render_tool_guide_button(
            "tshirt-header-guide",
            ActiveView::TShirtEstimator,
            self.app_state.clone(),
        );
        let right_actions = h_flex()
            .items_center()
            .gap_2()
            .child(reset_btn)
            .children(guide_btn)
            .into_any_element();

        v_flex()
            .size_full()
            .bg(bg)
            .text_color(fg)
            .child(render_tool_header(
                ActiveView::TShirtEstimator,
                Some(right_actions),
                cx,
            ))
            .child(div().flex_1().min_h_0().w_full().child(
                if matches!(self.stage, EstimatorStage::Idle) {
                    self.render_start_screen(cx)
                } else {
                    v_flex()
                        .size_full()
                        .child(self.render_context_bar(cx))
                        .child(
                            div()
                                .flex_1()
                                .min_h_0()
                                .w_full()
                                .child(self.render_right_pane(cx)),
                        )
                        .into_any_element()
                },
            ))
    }
}
