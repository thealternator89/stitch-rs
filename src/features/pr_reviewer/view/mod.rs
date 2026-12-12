mod comment_actions;
mod comment_card;
mod comments_pane;
mod pipeline;
mod pipeline_events;
mod progress_pane;
mod selector_actions;
mod selector_pane;
mod setup_config_pane;
mod state;
mod workspace_pane;

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::select::{SearchableVec, SelectEvent, SelectState};
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IndexPath, Sizable as _, h_flex, v_flex,
};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement as _,
    Render, Styled as _, Subscription, Task, Window, div, hsla, prelude::FluentBuilder as _, px,
};
use tokio::sync::watch;

use crate::app_state::{ActiveView, AppState};
use crate::features::pr_reviewer::phase_loader::load_phases_from_disk;
use crate::features::pr_reviewer::service::PrReviewerService;
use crate::features::settings::SettingsTab;
use crate::infrastructure::copilot::CopilotService;
use crate::infrastructure::git::GitService;
use crate::infrastructure::runtime::spawn_tokio;
use crate::infrastructure::stitch_review_detector::is_stitch_review_running;
use crate::types::{
    AppSettings, CopilotUsage, PhaseProgress, PrMetadata, ReviewComment, ReviewPersona,
    max_parallelism_limit, resolve_effective_parallelism, system_cpu_count,
};
use crate::ui::components::{
    ModelDropdown, ModelDropdownEvent, ModelDropdownMode, normalize_default_model,
    render_tool_guide_button, render_tool_header, render_tool_reset_button,
};

use state::{
    ActiveReviewSession, CommentViewMode, PersonaOption, PhaseChecklistItem, PrSelectorTab,
    ReviewerStage, build_persona_options, is_code_source_configured, pr_author_key,
    update_stitch_review_running_state,
};

const STITCH_REVIEW_POLL_INTERVAL: Duration = Duration::from_secs(4);

pub struct PrReviewerView {
    app_state: Entity<AppState>,
    git_service: Arc<GitService>,
    pr_service: Arc<PrReviewerService>,
    stage: ReviewerStage,

    // PR selector state
    active_tab: PrSelectorTab,
    pr_list: Vec<PrMetadata>,
    is_loading_prs: bool,
    pr_list_error: Option<String>,
    initial_prs_loaded: bool,
    prs_request_gen: u64,
    search_input: Entity<InputState>,
    manual_pr_input: Entity<InputState>,
    repo_path_input: Entity<InputState>,
    repo_path_modified: bool,
    selected_pr: Option<PrMetadata>,
    pr_detail_gen: u64,
    loading_pr_details: bool,

    // Review configuration state
    phases: Vec<PhaseChecklistItem>,
    critic_enabled: bool,
    checkout_error: Option<String>,
    status_notice: Option<String>,
    model_dropdown: Entity<ModelDropdown>,
    selected_model: String,
    user_overrode_model: bool,
    cpu_count: usize,
    max_parallelism: usize,
    parallelism_slider: Entity<SliderState>,
    user_overrode_parallelism: bool,
    personas: Vec<ReviewPersona>,
    selected_persona: String,
    persona_select: Entity<SelectState<SearchableVec<PersonaOption>>>,
    custom_instructions_input: Entity<TextareaState>,

    // Active session & pipeline state
    active_session: Option<ActiveReviewSession>,
    is_preparing_checkout: bool,
    context_expanded: bool,
    show_diff_files: bool,
    is_reviewing: bool,
    is_critiquing: bool,
    has_reviewed: bool,
    has_critiqued: bool,
    review_cancel_tx: Option<watch::Sender<bool>>,
    phase_progress: Vec<PhaseProgress>,
    last_status_time: Option<String>,
    last_usage: Option<CopilotUsage>,
    last_db_session_id: Option<i64>,

    // Comments & error state
    comments: Vec<ReviewComment>,
    critiqued_comments: Vec<ReviewComment>,
    comment_view_mode: CommentViewMode,
    collapsed_comments: HashSet<String>,
    expanded_rejected_comments: HashSet<String>,
    posting_comment_ids: HashSet<String>,
    comment_render_rev: u64,
    review_gen: u64,
    post_gen: u64,
    review_error: Option<String>,
    post_error: Option<String>,
    stitch_review_running: bool,
    stitch_review_warning_dismissed: bool,
    stitch_review_poll_task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl PrReviewerView {
    pub fn new(
        app_state: Entity<AppState>,
        initial_settings: &AppSettings,
        copilot_service: Arc<CopilotService>,
        git_service: Arc<GitService>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let pr_service = Arc::new(PrReviewerService::new(
            Arc::clone(&git_service),
            Arc::clone(&copilot_service),
        ));

        let search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Filter by title, PR ID, author, or repo...")
        });
        let manual_pr_input = cx.new(|cx| {
            let placeholder = if initial_settings.sources.code == "github" {
                "https://github.com/owner/repo/pull/123 or PR #"
            } else {
                "https://dev.azure.com/org/project/_git/repo/pullrequest/123 or PR #"
            };
            InputState::new(window, cx).placeholder(placeholder)
        });
        let repo_path_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("/path/to/local/repository"));

        let selected_model = normalize_default_model(&initial_settings.copilot_model);
        let model_dropdown = cx.new(|cx| {
            ModelDropdown::new(
                app_state.clone(),
                selected_model.clone(),
                Vec::new(),
                ModelDropdownMode::ToolOverride,
                window,
                cx,
            )
        });

        let cpu_count = system_cpu_count();
        let max_limit = max_parallelism_limit(cpu_count);
        let max_parallelism =
            resolve_effective_parallelism(None, initial_settings.max_parallelism, cpu_count);
        let parallelism_slider = cx.new(|_| {
            SliderState::new()
                .min(1.0)
                .max(max_limit.max(2) as f32)
                .step(1.0)
                .default_value(max_parallelism as f32)
        });

        let personas = initial_settings.pr_reviewer.personas.clone();
        let persona_options = build_persona_options(&personas);
        let persona_select = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(persona_options),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });

        let custom_instructions_input = cx.new(|cx| {
            TextareaState::new(window, cx).placeholder(
                "E.g., Focus on security, look out for proper error handling, verify database queries, etc.",
            )
        });

        let phases = load_phases_from_disk()
            .into_iter()
            .map(|phase| PhaseChecklistItem {
                phase,
                enabled: true,
            })
            .collect();

        let search_sub = cx.subscribe(&search_input, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });

        let manual_sub =
            cx.subscribe_in(
                &manual_pr_input,
                window,
                |this, _, event, window, cx| match event {
                    InputEvent::PressEnter { .. } => this.handle_manual_pr_submit(window, cx),
                    InputEvent::Change => cx.notify(),
                    _ => {}
                },
            );

        let repo_sub = cx.subscribe(&repo_path_input, |this, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.repo_path_modified = false;
                this.checkout_error = None;
                cx.notify();
            }
        });

        let model_sub = cx.subscribe(&model_dropdown, |this, _, event, cx| {
            let ModelDropdownEvent::Changed(model_id) = event;
            this.selected_model = model_id.clone();
            this.user_overrode_model = true;
            cx.notify();
        });

        let custom_inst_sub = cx.subscribe(&custom_instructions_input, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });

        let slider_sub = cx.subscribe(&parallelism_slider, |this, _, event, cx| {
            let limit = max_parallelism_limit(this.cpu_count);
            match event {
                SliderEvent::Change(val) | SliderEvent::Release(val) => {
                    let next = (val.start().round() as usize).clamp(1, limit);
                    this.max_parallelism = next;
                    this.user_overrode_parallelism = true;
                    cx.notify();
                }
            }
        });

        let persona_sub = cx.subscribe(&persona_select, |this, _, event, cx| {
            if let SelectEvent::Confirm(Some(value)) = event {
                let chosen = value.clone();
                this.selected_persona = chosen.clone();
                let active_pr = this
                    .selected_pr
                    .as_ref()
                    .or_else(|| this.active_session.as_ref().map(|s| &s.pr));
                if let Some(author_key) = active_pr.map(pr_author_key).filter(|k| !k.is_empty()) {
                    this.app_state.update(cx, |state, cx| {
                        state.settings.author_personas.insert(author_key, chosen);
                        let _ = state.save_settings();
                        cx.notify();
                    });
                }
                cx.notify();
            }
        });

        let state_sub = cx.observe_in(&app_state, window, |this, app_state, window, cx| {
            let (
                is_active,
                code_ready,
                models,
                models_loading,
                next_personas,
                settings_parallel,
                default_model,
            ) = {
                let state = app_state.read(cx);
                (
                    state.active_view == Some(ActiveView::PrReviewer),
                    is_code_source_configured(&state.settings),
                    state.copilot_models.clone(),
                    state.models_loading,
                    state.settings.pr_reviewer.personas.clone(),
                    state.settings.max_parallelism,
                    normalize_default_model(&state.settings.copilot_model),
                )
            };
            this.reconcile_phase_models(&models, models_loading);
            if !this.user_overrode_model && default_model != this.selected_model {
                this.selected_model = default_model.clone();
                this.model_dropdown.update(cx, |dd, cx| {
                    dd.set_selected_model(default_model, window, cx);
                });
            }
            if next_personas != this.personas {
                this.personas = next_personas;
                if this.selected_persona != "None"
                    && !this
                        .personas
                        .iter()
                        .any(|p| p.name == this.selected_persona)
                {
                    this.selected_persona = "None".to_string();
                }
                let options = build_persona_options(&this.personas);
                let chosen = this.selected_persona.clone();
                this.persona_select.update(cx, |select, cx| {
                    select.set_items(SearchableVec::new(options), window, cx);
                    select.set_selected_value(&chosen, window, cx);
                });
            }
            if !this.user_overrode_parallelism && this.cpu_count >= 4 {
                let synced = resolve_effective_parallelism(None, settings_parallel, this.cpu_count);
                if synced != this.max_parallelism {
                    this.max_parallelism = synced;
                    this.parallelism_slider.update(cx, |slider, cx| {
                        slider.set_value(synced as f32, window, cx);
                    });
                }
            }
            if is_active && code_ready && !this.initial_prs_loaded && !this.is_loading_prs {
                this.load_project_prs(window, cx);
            }
            this.sync_stitch_review_polling(is_active, window, cx);
            cx.notify();
        });

        let activation_sub = cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active()
                && this.app_state.read(cx).active_view == Some(ActiveView::PrReviewer)
            {
                this.refresh_stitch_review_status_once(window, cx);
            }
        });

        let mut view = Self {
            app_state,
            git_service,
            pr_service,
            stage: ReviewerStage::Setup,
            active_tab: PrSelectorTab::Assigned,
            pr_list: Vec::new(),
            is_loading_prs: false,
            pr_list_error: None,
            initial_prs_loaded: false,
            prs_request_gen: 0,
            search_input,
            manual_pr_input,
            repo_path_input,
            repo_path_modified: false,
            selected_pr: None,
            pr_detail_gen: 0,
            loading_pr_details: false,
            phases,
            critic_enabled: initial_settings.pr_reviewer.critic_enabled,
            checkout_error: None,
            status_notice: None,
            active_session: None,
            is_preparing_checkout: false,
            context_expanded: false,
            model_dropdown,
            selected_model,
            user_overrode_model: false,
            cpu_count,
            max_parallelism,
            parallelism_slider,
            user_overrode_parallelism: false,
            personas,
            selected_persona: "None".to_string(),
            persona_select,
            custom_instructions_input,
            show_diff_files: false,
            is_reviewing: false,
            is_critiquing: false,
            has_reviewed: false,
            has_critiqued: false,
            review_cancel_tx: None,
            phase_progress: Vec::new(),
            last_status_time: None,
            last_usage: None,
            last_db_session_id: None,
            comments: Vec::new(),
            critiqued_comments: Vec::new(),
            comment_view_mode: if initial_settings.pr_reviewer.critic_enabled {
                CommentViewMode::Critiqued
            } else {
                CommentViewMode::Unvalidated
            },
            collapsed_comments: HashSet::new(),
            expanded_rejected_comments: HashSet::new(),
            posting_comment_ids: HashSet::new(),
            comment_render_rev: 0,
            review_gen: 0,
            post_gen: 0,
            review_error: None,
            post_error: None,
            stitch_review_running: false,
            stitch_review_warning_dismissed: false,
            stitch_review_poll_task: None,
            _subscriptions: vec![
                search_sub,
                manual_sub,
                repo_sub,
                model_sub,
                custom_inst_sub,
                slider_sub,
                persona_sub,
                state_sub,
                activation_sub,
            ],
        };

        if view.app_state.read(cx).active_view == Some(ActiveView::PrReviewer) {
            view.sync_stitch_review_polling(true, window, cx);
        }

        view
    }

    fn sync_stitch_review_polling(
        &mut self,
        is_active: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !is_active {
            self.stitch_review_poll_task = None;
            return;
        }
        if self.stitch_review_poll_task.is_some() {
            return;
        }

        let view = cx.entity();
        self.stitch_review_poll_task = Some(window.spawn(cx, async move |cx| {
            loop {
                let running = spawn_tokio(async {
                    tokio::task::spawn_blocking(is_stitch_review_running)
                        .await
                        .unwrap_or(false)
                })
                .await
                .unwrap_or(false);

                let should_continue = cx
                    .update(|_, cx| {
                        view.update(cx, |this, cx| {
                            if update_stitch_review_running_state(
                                &mut this.stitch_review_running,
                                &mut this.stitch_review_warning_dismissed,
                                running,
                            ) {
                                cx.notify();
                            }
                        });
                    })
                    .is_ok();
                if !should_continue {
                    break;
                }

                cx.background_executor()
                    .timer(STITCH_REVIEW_POLL_INTERVAL)
                    .await;
            }
        }));
    }

    fn refresh_stitch_review_status_once(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let running = spawn_tokio(async {
                    tokio::task::spawn_blocking(is_stitch_review_running)
                        .await
                        .unwrap_or(false)
                })
                .await
                .unwrap_or(false);

                let _ = cx.update(|_, cx| {
                    view.update(cx, |this, cx| {
                        if update_stitch_review_running_state(
                            &mut this.stitch_review_running,
                            &mut this.stitch_review_warning_dismissed,
                            running,
                        ) {
                            cx.notify();
                        }
                    });
                });
            })
            .detach();
    }

    fn render_stitch_review_running_banner(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);

        h_flex()
            .w_full()
            .px_6()
            .py_2p5()
            .gap_3()
            .items_center()
            .border_b_1()
            .border_color(amber.opacity(0.35))
            .bg(amber.opacity(0.08))
            .child(
                Icon::new(LucideIcon::TriangleAlert)
                    .small()
                    .text_color(amber)
                    .flex_shrink_0(),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(amber)
                            .child("Stitch Review is currently running"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.foreground)
                            .child("Stitch Review is already running in the background. Running PR reviews in both apps at the same time may cause duplicate reviews, local Git checkout conflicts, or extra Copilot usage."),
                    ),
            )
            .child(
                Button::new("pr-dismiss-stitch-review-warning")
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(LucideIcon::X).xsmall())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.stitch_review_warning_dismissed = true;
                        cx.notify();
                    })),
            )
    }
}

impl Render for PrReviewerView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (bg, code_ready) = {
            let theme = cx.theme();
            let settings = &self.app_state.read(cx).settings;
            (theme.background, is_code_source_configured(settings))
        };
        let app_state_for_header = self.app_state.clone();
        let reset_state = self.reset_state(cx);
        let view_for_reset = cx.entity();
        let guide_btn = render_tool_guide_button(
            "pr-header-guide",
            ActiveView::PrReviewer,
            self.app_state.clone(),
        );

        let header_actions = h_flex()
            .items_center()
            .gap_2()
            .child(
                Button::new("pr-open-phases-folder")
                    .ghost()
                    .small()
                    .icon(Icon::new(LucideIcon::FolderOpen).small())
                    .label("Open Phases Folder")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_phases_folder(cx);
                    })),
            )
            .child(
                Button::new("pr-reload-phases")
                    .ghost()
                    .small()
                    .disabled(self.is_reviewing)
                    .icon(Icon::new(LucideIcon::RefreshCw).small())
                    .label("Reload Phases")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.reload_phases(cx);
                    })),
            )
            .when(!code_ready, |row| {
                row.child(
                    Button::new("pr-header-connectors")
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
                "pr-header-reset",
                reset_state,
                move |window, cx| {
                    view_for_reset.update(cx, |this, cx| {
                        this.request_reset(window, cx);
                    });
                },
            ))
            .children(guide_btn)
            .into_any_element();

        let body: AnyElement = match (self.stage, self.active_session.as_ref()) {
            (ReviewerStage::Workspace, Some(session)) => self.render_workspace_view(session, cx),
            _ => h_resizable("pr-reviewer-setup-split")
                .child(
                    resizable_panel()
                        .size(px(400.))
                        .size_range(px(330.)..px(580.))
                        .child(self.render_selector_pane(cx)),
                )
                .child(resizable_panel().child(self.render_setup_config_pane(cx)))
                .into_any_element(),
        };

        v_flex()
            .size_full()
            .bg(bg)
            .child(render_tool_header(
                ActiveView::PrReviewer,
                Some(header_actions),
                cx,
            ))
            .when(
                self.stitch_review_running && !self.stitch_review_warning_dismissed,
                |col| col.child(self.render_stitch_review_running_banner(cx)),
            )
            .child(div().flex_1().min_h_0().w_full().child(body))
    }
}
