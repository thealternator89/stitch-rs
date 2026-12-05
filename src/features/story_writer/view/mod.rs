mod fetch_actions;
mod generation_actions;
mod start_screen;
mod state;
mod story_cards;

use std::collections::HashMap;

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, TextareaState};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div, prelude::FluentBuilder as _,
};

use crate::app_state::{ActiveView, AppState};
use crate::features::settings::SettingsTab;
use crate::features::story_writer::service::ActiveStoryGenerationHandle;
use crate::types::{AppSettings, CopilotUsage, DocPageData, TicketData};
use crate::ui::components::{
    AutocompleteInput, DirectIdMode, ModelDropdown, ModelDropdownEvent, ModelDropdownMode,
    normalize_default_model, render_active_error_banner, render_notice_banner,
    render_tool_guide_button, render_tool_header, render_tool_reset_button, ticket_id_mode_for,
};

use state::{StoryCardItem, StoryWriterStage};

pub struct StoryWriterView {
    app_state: Entity<AppState>,
    page_search: Entity<AutocompleteInput>,
    page_search_cache: HashMap<String, DocPageData>,
    selected_page_id: Option<String>,
    fetched_page: Option<DocPageData>,
    fetching_page: bool,
    page_fetch_gen: u64,
    feature_search: Entity<AutocompleteInput>,
    feature_search_cache: HashMap<String, TicketData>,
    selected_feature_id: Option<String>,
    fetched_feature: Option<TicketData>,
    fetching_feature: bool,
    feature_fetch_gen: u64,
    additional_context_input: Entity<TextareaState>,
    model_dropdown: Entity<ModelDropdown>,
    selected_model: String,
    user_overrode_model: bool,
    stage: StoryWriterStage,
    context_expanded: bool,
    stories: Vec<StoryCardItem>,
    next_story_id: usize,
    is_generating: bool,
    generation_id: u64,
    active_handle: Option<ActiveStoryGenerationHandle>,
    generation_usage: Option<CopilotUsage>,
    last_db_session_id: Option<i64>,
    card_errors: HashMap<usize, String>,
    created_ticket_ids: HashMap<usize, String>,
    validation_error: Option<String>,
    status_notice: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl StoryWriterView {
    pub fn new(
        app_state: Entity<AppState>,
        initial_settings: &AppSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let initial_model = normalize_default_model(&initial_settings.copilot_model);
        let initial_feature_mode = ticket_id_mode_for(initial_settings);

        let page_search = cx.new(|cx| {
            AutocompleteInput::new(
                "story-page-search",
                "Search Confluence page by title or ID...",
                DirectIdMode::NumericOnly,
                "No Confluence pages found.",
                "Searching pages...",
                window,
                cx,
            )
        });

        let feature_search = cx.new(|cx| {
            AutocompleteInput::new(
                "story-feature-search",
                "Search features by title or ID...",
                initial_feature_mode,
                "No features found.",
                "Searching features...",
                window,
                cx,
            )
        });

        let additional_context_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("e.g., focus on backend APIs or split stories by component...")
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
            this.feature_search.update(cx, |input, cx| {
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

        let page_sub = cx.subscribe_in(&page_search, window, |this, _, event, window, cx| {
            this.handle_page_autocomplete_event(event.clone(), window, cx);
        });

        let feature_sub = cx.subscribe_in(&feature_search, window, |this, _, event, window, cx| {
            this.handle_feature_autocomplete_event(event.clone(), window, cx);
        });

        let context_sub = cx.subscribe(&additional_context_input, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });

        Self {
            app_state,
            page_search,
            page_search_cache: HashMap::new(),
            selected_page_id: None,
            fetched_page: None,
            fetching_page: false,
            page_fetch_gen: 0,
            feature_search,
            feature_search_cache: HashMap::new(),
            selected_feature_id: None,
            fetched_feature: None,
            fetching_feature: false,
            feature_fetch_gen: 0,
            additional_context_input,
            model_dropdown,
            selected_model: initial_model,
            user_overrode_model: false,
            stage: StoryWriterStage::Idle,
            context_expanded: false,
            stories: Vec::new(),
            next_story_id: 1,
            is_generating: false,
            generation_id: 0,
            active_handle: None,
            generation_usage: None,
            last_db_session_id: None,
            card_errors: HashMap::new(),
            created_ticket_ids: HashMap::new(),
            validation_error: None,
            status_notice: None,
            _subscriptions: vec![state_sub, model_sub, page_sub, feature_sub, context_sub],
        }
    }
}

impl Render for StoryWriterView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let bg = theme.background;
        let fg = theme.foreground;

        let settings = &self.app_state.read(cx).settings;
        let connectors_ready = settings.sources.docs == "atlassian"
            && settings.connectors.is_atlassian_configured()
            && match settings.sources.issues.as_str() {
                "azureDevOps" => settings.connectors.is_azure_configured(),
                "github" => settings.connectors.is_github_configured(),
                _ => false,
            };
        let app_state_for_header = self.app_state.clone();
        let reset_state = self.reset_state(cx);
        let view_for_reset = cx.entity();
        let guide_btn = render_tool_guide_button(
            "story-header-guide",
            ActiveView::StoryWriter,
            self.app_state.clone(),
        );

        let header_actions = h_flex()
            .items_center()
            .gap_2()
            .when(!connectors_ready, |header| {
                header.child(
                    Button::new("story-header-connectors")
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
                "story-header-reset",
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
            .text_color(fg)
            .child(render_tool_header(
                ActiveView::StoryWriter,
                Some(header_actions),
                cx,
            ))
            .child(div().flex_1().min_h_0().w_full().child(
                if self.stage == StoryWriterStage::Idle {
                    self.render_start_screen(cx)
                } else {
                    let view_for_dismiss_err = cx.entity();
                    let view_for_dismiss_notice = cx.entity();
                    v_flex()
                        .size_full()
                        .child(self.render_context_bar(cx))
                        .when_some(self.validation_error.clone(), |col, err| {
                            col.child(render_active_error_banner(
                                "story-dismiss-active-error",
                                err,
                                move |_, cx| {
                                    view_for_dismiss_err.update(cx, |this, cx| {
                                        this.validation_error = None;
                                        cx.notify();
                                    });
                                },
                                cx,
                            ))
                        })
                        .when_some(self.status_notice.clone(), |col, note| {
                            col.child(div().mx_6().mt_3().child(render_notice_banner(
                                "story-dismiss-active-notice",
                                note,
                                move |_, cx| {
                                    view_for_dismiss_notice.update(cx, |this, cx| {
                                        this.status_notice = None;
                                        cx.notify();
                                    });
                                },
                                cx,
                            )))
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
