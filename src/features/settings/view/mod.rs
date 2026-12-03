mod actions;
mod copilot_tab;
mod general_tab;

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    div, px,
};

use crate::app_state::{ActiveView, AppState};
use crate::features::settings::connectors::ConnectorsSettingsView;
use crate::features::settings::pr_reviewer::PrReviewerSettingsView;
use crate::features::settings::prompts::PromptsSettingsView;
use crate::infrastructure::git::GitService;
use crate::types::AppSettings;
use crate::ui::components::{
    ModelDropdown, ModelDropdownEvent, ModelDropdownMode, render_tool_header,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    General,
    Connectors,
    Copilot,
    Prompts,
    PrReviewer,
}

impl SettingsTab {
    const ALL: &'static [Self] = &[
        Self::General,
        Self::Connectors,
        Self::Copilot,
        Self::Prompts,
        Self::PrReviewer,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Connectors => "Connectors",
            Self::Copilot => "GitHub Copilot",
            Self::Prompts => "Prompts",
            Self::PrReviewer => "PR Reviewer",
        }
    }

    fn icon(self) -> LucideIcon {
        match self {
            Self::General => LucideIcon::SlidersHorizontal,
            Self::Connectors => LucideIcon::Plug,
            Self::Copilot => LucideIcon::Bot,
            Self::Prompts => LucideIcon::FileCode,
            Self::PrReviewer => LucideIcon::GitPullRequest,
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::General => "settings-tab-general",
            Self::Connectors => "settings-tab-connectors",
            Self::Copilot => "settings-tab-copilot",
            Self::Prompts => "settings-tab-prompts",
            Self::PrReviewer => "settings-tab-pr-reviewer",
        }
    }
}

pub struct SettingsView {
    app_state: Entity<AppState>,
    git_service: Arc<GitService>,
    active_tab: SettingsTab,
    connectors_view: Entity<ConnectorsSettingsView>,
    prompts_view: Entity<PromptsSettingsView>,
    pr_reviewer_view: Entity<PrReviewerSettingsView>,
    worktree_dir_input: Entity<InputState>,
    solution_design_dir_input: Entity<InputState>,
    last_synced_solution_design_dir: Option<PathBuf>,
    default_model_dropdown: Entity<ModelDropdown>,
    orphaned_worktrees: Vec<PathBuf>,
    scanning_worktrees: bool,
    cleaning_worktrees: bool,
    worktree_cleanup_feedback: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl SettingsView {
    pub fn new(
        app_state: Entity<AppState>,
        initial_settings: &AppSettings,
        git_service: Arc<GitService>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let initial_worktree_dir_path = initial_settings.git_worktree_base_dir.clone();
        let initial_worktree_dir = initial_worktree_dir_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();

        let initial_solution_design_dir_path = initial_settings.solution_design_base_dir.clone();
        let initial_solution_design_dir = initial_solution_design_dir_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();

        let initial_model = initial_settings.copilot_model.clone();

        let worktree_dir_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Select or enter a directory for Git worktrees...")
                .default_value(initial_worktree_dir)
        });

        let solution_design_dir_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Select or enter a base directory for Solution Designer projects...")
                .default_value(initial_solution_design_dir)
        });

        let default_model_dropdown = cx.new(|cx| {
            ModelDropdown::new(
                app_state.clone(),
                initial_model,
                Vec::new(),
                ModelDropdownMode::SettingsDefault,
                window,
                cx,
            )
        });

        let state_sub = cx.observe_in(&app_state, window, |this, app_state, window, cx| {
            let next_sd_dir = app_state.read(cx).settings.solution_design_base_dir.clone();
            if next_sd_dir != this.last_synced_solution_design_dir {
                this.last_synced_solution_design_dir = next_sd_dir.clone();
                let next_str = next_sd_dir
                    .as_ref()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default();
                this.solution_design_dir_input.update(cx, |input, cx| {
                    input.set_value(next_str, window, cx);
                });
            }
            cx.notify();
        });

        let worktree_sub =
            cx.subscribe_in(&worktree_dir_input, window, |this, _, event, window, cx| {
                if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                    this.save_worktree_dir_from_input(window, cx);
                }
            });

        let solution_design_sub = cx.subscribe_in(
            &solution_design_dir_input,
            window,
            |this, _, event, window, cx| {
                if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                    this.save_solution_design_dir_from_input(window, cx);
                }
            },
        );

        let model_sub = cx.subscribe(&default_model_dropdown, |this, _, event, cx| {
            let ModelDropdownEvent::Changed(model_id) = event;
            let model_id = model_id.clone();
            this.app_state.update(cx, |state, cx| {
                state.settings.copilot_model = model_id;
                if let Err(err) = state.save_settings() {
                    eprintln!("Warning: failed to save default Copilot model: {err}");
                }
                cx.notify();
            });
        });

        let connectors_view = cx.new(|cx| {
            ConnectorsSettingsView::new(app_state.clone(), initial_settings, window, cx)
        });
        let prompts_view = cx.new(|cx| {
            PromptsSettingsView::new(app_state.clone(), initial_settings, window, cx)
        });
        let pr_reviewer_view = cx.new(|cx| {
            PrReviewerSettingsView::new(app_state.clone(), initial_settings, window, cx)
        });

        let mut view = Self {
            app_state,
            git_service,
            active_tab: SettingsTab::default(),
            connectors_view,
            prompts_view,
            pr_reviewer_view,
            worktree_dir_input,
            solution_design_dir_input,
            last_synced_solution_design_dir: initial_solution_design_dir_path,
            default_model_dropdown,
            orphaned_worktrees: Vec::new(),
            scanning_worktrees: false,
            cleaning_worktrees: false,
            worktree_cleanup_feedback: None,
            _subscriptions: vec![
                state_sub,
                worktree_sub,
                solution_design_sub,
                model_sub,
            ],
        };

        view.scan_worktrees(initial_worktree_dir_path, window, cx);
        view
    }

    pub fn set_tab(&mut self, tab: SettingsTab) {
        self.active_tab = tab;
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();

        v_flex()
            .w(px(208.))
            .h_full()
            .flex_shrink_0()
            .p_3()
            .gap_1()
            .bg(theme.sidebar)
            .border_r_1()
            .border_color(theme.border)
            .child(
                div()
                    .px_2p5()
                    .py_2()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.muted_foreground)
                    .child("SETTINGS"),
            )
            .children(SettingsTab::ALL.iter().copied().map(|tab| {
                let is_active = self.active_tab == tab;
                let bg = if is_active {
                    theme.secondary
                } else {
                    theme.transparent
                };
                let fg = if is_active {
                    theme.foreground
                } else {
                    theme.muted_foreground
                };
                let weight = if is_active {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                };

                h_flex()
                    .id(tab.id())
                    .items_center()
                    .gap_2p5()
                    .px_2p5()
                    .py_2()
                    .rounded(theme.radius)
                    .cursor_pointer()
                    .bg(bg)
                    .text_sm()
                    .font_weight(weight)
                    .text_color(fg)
                    .hover(|s| s.bg(theme.secondary_hover).text_color(theme.foreground))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.active_tab = tab;
                        cx.notify();
                    }))
                    .child(Icon::new(tab.icon()).small())
                    .child(tab.label())
            }))
    }
}

impl Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let header_bg = theme.background;
        let header_fg = theme.foreground;

        let active_content = match self.active_tab {
            SettingsTab::General => self.render_general_tab(cx).into_any_element(),
            SettingsTab::Connectors => self.connectors_view.clone().into_any_element(),
            SettingsTab::Copilot => self.render_copilot_tab(cx).into_any_element(),
            SettingsTab::Prompts => self.prompts_view.clone().into_any_element(),
            SettingsTab::PrReviewer => self.pr_reviewer_view.clone().into_any_element(),
        };

        v_flex()
            .size_full()
            .bg(header_bg)
            .text_color(header_fg)
            .child(render_tool_header(ActiveView::Settings, None, cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.render_sidebar(cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_hidden()
                            .child(
                                v_flex()
                                    .size_full()
                                    .overflow_y_scrollbar()
                                    .p_6()
                                    .child(active_content),
                            ),
                    ),
            )
    }
}
