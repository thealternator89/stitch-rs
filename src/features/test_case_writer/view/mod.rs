mod actions;
mod start_screen;
mod state;
mod table_actions;
mod table_pane;

use std::collections::HashMap;

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, TextareaState};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, IntoElement, ParentElement as _, Point,
    Render, ScrollHandle, Styled as _, Subscription, Window, div, prelude::FluentBuilder as _,
};

use crate::app_state::{ActiveView, AppState};
use crate::features::settings::SettingsTab;
use crate::features::test_case_writer::service::ActiveTestCaseGenerationHandle;
use crate::types::{AppSettings, CopilotUsage, TicketData};
use crate::ui::components::{
    AutocompleteInput, CopyFeedbackState, ModelDropdown, ModelDropdownEvent, ModelDropdownMode,
    ResetState, normalize_default_model, open_reset_confirm_modal, render_active_error_banner,
    render_notice_banner, render_tool_guide_button, render_tool_header, render_tool_reset_button,
    ticket_id_mode_for,
};

use state::{PublishAction, TestCaseRow, TestCaseWriterStage};

pub struct TestCaseWriterView {
    app_state: Entity<AppState>,
    ticket_search: Entity<AutocompleteInput>,
    ticket_search_cache: HashMap<String, TicketData>,
    selected_ticket_id: Option<String>,
    fetched_ticket: Option<TicketData>,
    fetching_ticket: bool,
    ticket_fetch_generation: u64,
    additional_context_input: Entity<TextareaState>,
    model_dropdown: Entity<ModelDropdown>,
    selected_model: String,
    user_overrode_model: bool,
    stage: TestCaseWriterStage,
    context_expanded: bool,
    rows: Vec<TestCaseRow>,
    next_row_uid: usize,
    selected_row_uid: Option<usize>,
    table_focus_handle: FocusHandle,
    table_scroll_handle: ScrollHandle,
    test_cases_modified: bool,
    is_generating: bool,
    generation_id: u64,
    active_handle: Option<ActiveTestCaseGenerationHandle>,
    generation_usage: Option<CopilotUsage>,
    last_db_session_id: Option<i64>,
    posting_action: Option<PublishAction>,
    publish_feedback: Option<Result<String, String>>,
    publish_gen: u64,
    copy_feedback: CopyFeedbackState,
    validation_error: Option<String>,
    status_notice: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl TestCaseWriterView {
    pub fn new(
        app_state: Entity<AppState>,
        initial_settings: &AppSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let initial_model = normalize_default_model(&initial_settings.copilot_model);

        let initial_mode = ticket_id_mode_for(initial_settings);
        let ticket_search = cx.new(|cx| {
            AutocompleteInput::new(
                "tc-ticket-search",
                "Search tickets by title, text or ID...",
                initial_mode,
                "No tickets found.",
                "Searching work items...",
                window,
                cx,
            )
        });

        let additional_context_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("e.g., focus on edge cases or accessibility requirements...")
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

        let context_sub = cx.subscribe(&additional_context_input, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });

        Self {
            app_state,
            ticket_search,
            ticket_search_cache: HashMap::new(),
            selected_ticket_id: None,
            fetched_ticket: None,
            fetching_ticket: false,
            ticket_fetch_generation: 0,
            additional_context_input,
            model_dropdown,
            selected_model: initial_model,
            user_overrode_model: false,
            stage: TestCaseWriterStage::Idle,
            context_expanded: false,
            rows: Vec::new(),
            next_row_uid: 1,
            selected_row_uid: None,
            table_focus_handle: cx.focus_handle(),
            table_scroll_handle: ScrollHandle::new(),
            test_cases_modified: false,
            is_generating: false,
            generation_id: 0,
            active_handle: None,
            generation_usage: None,
            last_db_session_id: None,
            posting_action: None,
            publish_feedback: None,
            publish_gen: 0,
            copy_feedback: CopyFeedbackState::default(),
            validation_error: None,
            status_notice: None,
            _subscriptions: vec![state_sub, model_sub, ticket_sub, context_sub],
        }
    }

    fn reset_state(&self, cx: &App) -> ResetState {
        if self.is_generating || self.posting_action.is_some() {
            return ResetState::NeedsConfirmation { is_running: true };
        }
        if self.stage == TestCaseWriterStage::Workspace || !self.rows.is_empty() {
            return ResetState::NeedsConfirmation { is_running: false };
        }
        let has_dirty_inputs = self.ticket_search.read(cx).has_value(cx)
            || self.selected_ticket_id.is_some()
            || self.fetched_ticket.is_some()
            || self.fetching_ticket
            || !self
                .additional_context_input
                .read(cx)
                .value()
                .trim()
                .is_empty()
            || self.user_overrode_model
            || self.validation_error.is_some()
            || self.status_notice.is_some()
            || self.publish_feedback.is_some();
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
                    "This will cancel the active operation and clear all generated test cases and form inputs."
                } else {
                    "This will clear all generated test cases, edits/reordering, and form inputs."
                };
                open_reset_confirm_modal(
                    "Test Case Writer",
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
        self.generation_id = self.generation_id.wrapping_add(1);
        self.ticket_fetch_generation = self.ticket_fetch_generation.wrapping_add(1);
        self.publish_gen = self.publish_gen.wrapping_add(1);
        self.copy_feedback.reset();
        if let Some(handle) = self.active_handle.take() {
            handle.cancel();
        }
        self.ticket_search
            .update(cx, |input, cx| input.clear(window, cx));
        self.ticket_search_cache.clear();
        self.selected_ticket_id = None;
        self.fetched_ticket = None;
        self.fetching_ticket = false;
        self.additional_context_input
            .update(cx, |input, cx| input.set_value("", window, cx));

        let default_model =
            normalize_default_model(&self.app_state.read(cx).settings.copilot_model);
        self.user_overrode_model = false;
        self.selected_model = default_model.clone();
        self.model_dropdown.update(cx, |dd, cx| {
            dd.set_selected_model(default_model, window, cx);
        });

        self.stage = TestCaseWriterStage::Idle;
        self.context_expanded = false;
        self.rows.clear();
        self.selected_row_uid = None;
        self.table_scroll_handle.set_offset(Point::default());
        self.test_cases_modified = false;
        self.is_generating = false;
        self.generation_usage = None;
        self.last_db_session_id = None;
        self.posting_action = None;
        self.publish_feedback = None;
        self.validation_error = None;
        self.status_notice = None;

        self.app_state.update(cx, |state, cx| {
            state.set_task_status(ActiveView::TestCaseWriter, None);
            cx.notify();
        });
        cx.notify();
    }
}

impl Render for TestCaseWriterView {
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
            "tc-header-guide",
            ActiveView::TestCaseWriter,
            self.app_state.clone(),
        );

        let header_actions = h_flex()
            .items_center()
            .gap_2()
            .when(!connectors_ready, |header| {
                header.child(
                    Button::new("tc-header-connectors")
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
                "tc-header-reset",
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
                ActiveView::TestCaseWriter,
                Some(header_actions),
                cx,
            ))
            .child(div().flex_1().min_h_0().min_w_0().w_full().child(
                if self.stage == TestCaseWriterStage::Idle {
                    self.render_start_screen(cx)
                } else {
                    let view_for_dismiss_err = cx.entity();
                    let view_for_dismiss_notice = cx.entity();
                    v_flex()
                        .size_full()
                        .child(self.render_context_bar(cx))
                        .when_some(self.validation_error.clone(), |col, err| {
                            col.child(render_active_error_banner(
                                "tc-dismiss-active-error",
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
                                "tc-dismiss-active-notice",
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
                                .min_w_0()
                                .w_full()
                                .child(self.render_right_pane(cx)),
                        )
                        .into_any_element()
                },
            ))
    }
}
