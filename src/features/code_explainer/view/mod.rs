mod actions;
mod start_screen;
mod state;
mod workspace;

use std::sync::Arc;

use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, ScrollHandle,
    Styled as _, Subscription, Window, div, prelude::FluentBuilder as _,
};

use crate::app_state::{ActiveView, AppState};
use crate::features::code_explainer::service::CodeExplainerService;
use crate::infrastructure::copilot::CopilotService;
use crate::infrastructure::git::GitService;
use crate::types::{AppSettings, CopilotUsage};
use crate::ui::components::{
    CopyFeedbackState, ModelDropdown, ModelDropdownEvent, ModelDropdownMode, ResetState,
    new_chat_input_state, normalize_default_model, open_reset_confirm_modal,
    render_active_error_banner, render_tool_guide_button, render_tool_header,
    render_tool_reset_button, should_submit_chat_input,
};

use state::{FeedItem, RetryableTurn, Stage, TOOL_NAME, TurnRollbackSnapshot};

pub struct CodeExplainerView {
    app_state: Entity<AppState>,
    service: Arc<CodeExplainerService>,
    repo_path_input: Entity<InputState>,
    branch_input: Entity<InputState>,
    request_input: Entity<TextareaState>,
    model_dropdown: Entity<ModelDropdown>,
    selected_model: String,
    user_overrode_model: bool,
    stage: Stage,
    context_expanded: bool,
    is_generating: bool,
    is_waiting_for_user: bool,
    session_run_id: u64,
    feed: Vec<FeedItem>,
    next_feed_uid: usize,
    feed_scroll_handle: ScrollHandle,
    current_suggestions: Vec<String>,
    reply_input: Entity<TextareaState>,
    doc_markdown: String,
    doc_version: u64,
    is_refining: bool,
    refinement_input: Entity<TextareaState>,
    cumulative_usage: Option<CopilotUsage>,
    active_db_session_id: Option<i64>,
    saved_path: Option<Result<String, String>>,
    copy_feedback: CopyFeedbackState,
    validation_error: Option<String>,
    status_notice: Option<String>,
    last_retry_turn: Option<RetryableTurn>,
    pending_turn_rollback: Option<TurnRollbackSnapshot>,
    _subscriptions: Vec<Subscription>,
}

impl CodeExplainerView {
    pub fn new(
        app_state: Entity<AppState>,
        initial_settings: &AppSettings,
        copilot_service: Arc<CopilotService>,
        git_service: Arc<GitService>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let service = Arc::new(CodeExplainerService::new(copilot_service, git_service));
        let initial_model = normalize_default_model(&initial_settings.copilot_model);

        let repo_path_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("/path/to/local/project"));
        let branch_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Optional: branch to explore (blank = working copy)")
        });
        let request_input = cx.new(|cx| {
            TextareaState::new(window, cx).placeholder(
                "e.g., Explain how invoice totals and tax are calculated, from the API handler down to the database.",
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
                "Describe what to change or expand (e.g., 'Go deeper on the rounding rules' or 'Add a section on retries')...",
            )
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
            let default_model = normalize_default_model(&app_state.read(cx).settings.copilot_model);
            if !this.user_overrode_model && default_model != this.selected_model {
                this.selected_model = default_model.clone();
                this.model_dropdown.update(cx, |dd, cx| {
                    dd.set_selected_model(default_model, window, cx);
                });
            }
            cx.notify();
        });
        let model_sub = cx.subscribe(&model_dropdown, |this, _, event, cx| {
            let ModelDropdownEvent::Changed(model_id) = event;
            this.selected_model = model_id.clone();
            this.user_overrode_model = true;
            cx.notify();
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
        let reply_sub = cx.subscribe_in(&reply_input, window, |this, _, event, window, cx| {
            if should_submit_chat_input(event) {
                this.submit_reply_input(window, cx);
            } else if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let request_sub = cx.subscribe(&request_input, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let refine_sub = cx.subscribe(&refinement_input, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });

        Self {
            app_state,
            service,
            repo_path_input,
            branch_input,
            request_input,
            model_dropdown,
            selected_model: initial_model,
            user_overrode_model: false,
            stage: Stage::Idle,
            context_expanded: false,
            is_generating: false,
            is_waiting_for_user: false,
            session_run_id: 0,
            feed: Vec::new(),
            next_feed_uid: 1,
            feed_scroll_handle: ScrollHandle::new(),
            current_suggestions: Vec::new(),
            reply_input,
            doc_markdown: String::new(),
            doc_version: 0,
            is_refining: false,
            refinement_input,
            cumulative_usage: None,
            active_db_session_id: None,
            saved_path: None,
            copy_feedback: CopyFeedbackState::default(),
            validation_error: None,
            status_notice: None,
            last_retry_turn: None,
            pending_turn_rollback: None,
            _subscriptions: vec![
                state_sub,
                model_sub,
                repo_sub,
                branch_sub,
                reply_sub,
                request_sub,
                refine_sub,
            ],
        }
    }

    fn reset_state(&self, cx: &App) -> ResetState {
        if self.is_generating {
            return ResetState::NeedsConfirmation { is_running: true };
        }
        if self.stage != Stage::Idle || !self.doc_markdown.is_empty() || !self.feed.is_empty() {
            return ResetState::NeedsConfirmation { is_running: false };
        }
        let has_dirty_inputs = !self.repo_path_input.read(cx).value().trim().is_empty()
            || !self.branch_input.read(cx).value().trim().is_empty()
            || !self.request_input.read(cx).value().trim().is_empty()
            || self.user_overrode_model
            || self.validation_error.is_some()
            || self.status_notice.is_some()
            || self.saved_path.is_some();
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
                    "This will cancel the active investigation, stop the Copilot session, clean up any temporary worktree, and clear all inputs and conversation history."
                } else {
                    "This will end the current explainer session and clear the generated documentation, conversation history, and all form inputs."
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
        self.copy_feedback.reset();
        self.stop_and_reset(false, window, cx);
        self.repo_path_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.branch_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.request_input
            .update(cx, |input, cx| input.set_value("", window, cx));

        let default_model =
            normalize_default_model(&self.app_state.read(cx).settings.copilot_model);
        self.user_overrode_model = false;
        self.selected_model = default_model.clone();
        self.model_dropdown.update(cx, |dd, cx| {
            dd.set_selected_model(default_model, window, cx);
        });

        self.status_notice = None;
        cx.notify();
    }
}

impl Render for CodeExplainerView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bg = cx.theme().background;
        let reset_state = self.reset_state(cx);
        let view_for_reset = cx.entity();

        let reset_btn =
            render_tool_reset_button("explain-header-reset", reset_state, move |window, cx| {
                view_for_reset.update(cx, |this, cx| {
                    this.request_reset(window, cx);
                });
            })
            .into_any_element();

        let guide_btn = render_tool_guide_button(
            "explain-header-guide",
            ActiveView::CodeExplainer,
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
            .child(render_tool_header(
                ActiveView::CodeExplainer,
                Some(right_actions),
                cx,
            ))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(if self.stage == Stage::Idle {
                        self.render_start_screen(cx)
                    } else {
                        let view_for_dismiss = cx.entity();
                        v_flex()
                            .size_full()
                            .child(self.render_context_bar(cx))
                            .when_some(self.validation_error.clone(), |col, err| {
                                col.child(render_active_error_banner(
                                    "explain-dismiss-active-error",
                                    err,
                                    move |_, cx| {
                                        view_for_dismiss.update(cx, |this, cx| {
                                            this.validation_error = None;
                                            cx.notify();
                                        });
                                    },
                                    cx,
                                ))
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .child(self.render_right_pane(cx)),
                            )
                            .into_any_element()
                    }),
            )
    }
}
