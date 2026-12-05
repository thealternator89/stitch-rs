mod session_actions;
mod start_screen;
mod state;
mod ticket_actions;
mod workspace;

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, ScrollHandle,
    Styled as _, Subscription, Window, div, prelude::FluentBuilder as _,
};

use crate::app_state::{ActiveView, AppState};
use crate::features::settings::SettingsTab;
use crate::features::story_elaborator::service::StoryElaboratorService;
use crate::infrastructure::copilot::CopilotService;
use crate::infrastructure::git::GitService;
use crate::types::{AppSettings, CopilotUsage, TicketData};
use crate::ui::components::{
    AutocompleteInput, CopyFeedbackState, ModelDropdown, ModelDropdownEvent, ModelDropdownMode,
    new_chat_input_state, normalize_default_model, render_active_error_banner,
    render_tool_guide_button, render_tool_header, render_tool_reset_button,
    should_submit_chat_input, ticket_id_mode_for,
};

use state::{ElaboratorStage, FeedItem, RetryableTurn, TurnRollbackSnapshot};

pub struct StoryElaboratorView {
    app_state: Entity<AppState>,
    service: Arc<StoryElaboratorService>,
    ticket_search: Entity<AutocompleteInput>,
    ticket_search_cache: HashMap<String, TicketData>,
    selected_ticket_id: Option<String>,
    active_ticket_id: Option<String>,
    fetched_ticket: Option<TicketData>,
    fetching_ticket: bool,
    ticket_fetch_generation: u64,
    repo_path_input: Entity<InputState>,
    branch_input: Entity<InputState>,
    additional_context_input: Entity<TextareaState>,
    model_dropdown: Entity<ModelDropdown>,
    selected_model: String,
    user_overrode_model: bool,
    stage: ElaboratorStage,
    context_expanded: bool,
    is_generating: bool,
    is_waiting_for_user: bool,
    session_run_id: u64,
    feed: Vec<FeedItem>,
    next_feed_uid: usize,
    feed_scroll_handle: ScrollHandle,
    current_suggestions: Vec<String>,
    reply_input: Entity<TextareaState>,
    plan_markdown: String,
    plan_file_path: Option<String>,
    plan_version: usize,
    is_refining: bool,
    refinement_input: Entity<TextareaState>,
    cumulative_usage: Option<CopilotUsage>,
    active_db_session_id: Option<i64>,
    is_posting: bool,
    publish_feedback: Option<Result<String, String>>,
    publish_gen: u64,
    copy_feedback: CopyFeedbackState,
    validation_error: Option<String>,
    status_notice: Option<String>,
    last_retry_turn: Option<RetryableTurn>,
    pending_turn_rollback: Option<TurnRollbackSnapshot>,
    _subscriptions: Vec<Subscription>,
}

impl StoryElaboratorView {
    pub fn new(
        app_state: Entity<AppState>,
        initial_settings: &AppSettings,
        copilot_service: Arc<CopilotService>,
        git_service: Arc<GitService>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let service = Arc::new(StoryElaboratorService::new(copilot_service, git_service));
        let initial_model = normalize_default_model(&initial_settings.copilot_model);

        let initial_mode = ticket_id_mode_for(initial_settings);
        let ticket_search = cx.new(|cx| {
            AutocompleteInput::new(
                "elab-ticket-search",
                "Search tickets by title, text or ID...",
                initial_mode,
                "No tickets found.",
                "Searching work items...",
                window,
                cx,
            )
        });

        let repo_path_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("/path/to/local/repo (optional)"));
        let branch_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("develop")
                .default_value("develop")
        });
        let additional_context_input = cx.new(|cx| {
            TextareaState::new(window, cx).placeholder(
                "e.g., steer Copilot to focus on frontend architecture, database setup, or edge cases...",
            )
        });
        let reply_input =
            cx.new(|cx| new_chat_input_state("Type your answer and press Enter...", window, cx));
        let refinement_input = cx.new(|cx| {
            TextareaState::new(window, cx).placeholder(
                "Describe what changes you want to make (e.g., 'Split into two PRs' or 'Add migration rollback steps')...",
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
            let (default_model, next_mode) = {
                let settings = &app_state.read(cx).settings;
                (
                    normalize_default_model(&settings.copilot_model),
                    ticket_id_mode_for(settings),
                )
            };
            if !this.user_overrode_model && default_model != this.selected_model {
                this.selected_model = default_model.clone();
                this.model_dropdown.update(cx, |dd, cx| {
                    dd.set_selected_model(default_model, window, cx);
                });
            }
            this.ticket_search.update(cx, |input, cx| {
                input.set_direct_id_mode(next_mode, cx);
            });
            cx.notify();
        });

        let model_sub = cx.subscribe(&model_dropdown, |this, _, event, cx| {
            let ModelDropdownEvent::Changed(model_id) = event;
            this.selected_model = model_id.clone();
            this.user_overrode_model = true;
            cx.notify();
        });

        let ticket_sub = cx.subscribe_in(&ticket_search, window, |this, _, event, window, cx| {
            this.handle_ticket_autocomplete_event(event.clone(), window, cx);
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
        let context_sub = cx.subscribe(&additional_context_input, |_, _, event, cx| {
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

        Self {
            app_state,
            service,
            ticket_search,
            ticket_search_cache: HashMap::new(),
            selected_ticket_id: None,
            active_ticket_id: None,
            fetched_ticket: None,
            fetching_ticket: false,
            ticket_fetch_generation: 0,
            repo_path_input,
            branch_input,
            additional_context_input,
            model_dropdown,
            selected_model: initial_model,
            user_overrode_model: false,
            stage: ElaboratorStage::Idle,
            context_expanded: false,
            is_generating: false,
            is_waiting_for_user: false,
            session_run_id: 0,
            feed: Vec::new(),
            next_feed_uid: 1,
            feed_scroll_handle: ScrollHandle::new(),
            current_suggestions: Vec::new(),
            reply_input,
            plan_markdown: String::new(),
            plan_file_path: None,
            plan_version: 0,
            is_refining: false,
            refinement_input,
            cumulative_usage: None,
            active_db_session_id: None,
            is_posting: false,
            publish_feedback: None,
            publish_gen: 0,
            copy_feedback: CopyFeedbackState::default(),
            validation_error: None,
            status_notice: None,
            last_retry_turn: None,
            pending_turn_rollback: None,
            _subscriptions: vec![
                state_sub,
                model_sub,
                ticket_sub,
                repo_sub,
                branch_sub,
                context_sub,
                reply_sub,
                refine_sub,
            ],
        }
    }
}

impl Render for StoryElaboratorView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (bg, connectors_ready) = {
            let theme = cx.theme();
            let settings = &self.app_state.read(cx).settings;
            let ready = match settings.sources.issues.as_str() {
                "azureDevOps" => settings.connectors.is_azure_configured(),
                "github" => settings.connectors.is_github_configured(),
                _ => false,
            };
            (theme.background, ready)
        };
        let app_state_for_header = self.app_state.clone();
        let reset_state = self.reset_state(cx);
        let view_for_reset = cx.entity();
        let guide_btn = render_tool_guide_button(
            "elab-header-guide",
            ActiveView::StoryElaborator,
            self.app_state.clone(),
        );

        let header_actions = h_flex()
            .items_center()
            .gap_2()
            .when(!connectors_ready, |header| {
                header.child(
                    Button::new("elab-header-connectors")
                        .ghost()
                        .small()
                        .icon(Icon::new(LucideIcon::Plug).small())
                        .label("Connectors")
                        .on_click(move |_, _, cx| {
                            app_state_for_header.update(cx, |state, cx| {
                                state.navigate_to_settings_tab(SettingsTab::Connectors, cx);
                                cx.notify();
                            });
                        }),
                )
            })
            .child(render_tool_reset_button(
                "elab-header-reset",
                reset_state,
                move |window, cx| {
                    view_for_reset.update(cx, |this, cx| {
                        this.request_reset(window, cx);
                    });
                },
            ))
            .children(guide_btn)
            .into_any_element();

        v_flex()
            .size_full()
            .bg(bg)
            .child(render_tool_header(
                ActiveView::StoryElaborator,
                Some(header_actions),
                cx,
            ))
            .child(div().flex_1().min_h_0().w_full().child(
                if self.stage == ElaboratorStage::Idle {
                    self.render_start_screen(cx)
                } else {
                    let view_for_dismiss = cx.entity();
                    v_flex()
                        .size_full()
                        .child(self.render_context_bar(cx))
                        .when_some(self.validation_error.clone(), |col, err| {
                            col.child(render_active_error_banner(
                                "elab-dismiss-active-error",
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
                },
            ))
    }
}
