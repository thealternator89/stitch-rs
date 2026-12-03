use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::Select;
use gpui_kit::component::slider::Slider;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, Theme, h_flex, v_flex,
};
use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div, hsla,
    prelude::FluentBuilder as _, px,
};

use crate::features::pr_reviewer::phase_loader::pr_reviewer_root_dir;
use crate::types::{PrMetadata, max_parallelism_limit};
use crate::ui::components::{render_inline_error_box, render_inline_success_box};

use super::PrReviewerView;
use super::state::{RenderedPhaseGroup, ReviewerStage, group_phases_for_render};

impl PrReviewerView {
    pub(super) fn render_setup_config_pane(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let (models, models_loading, worktree_enabled) = {
            let state = self.app_state.read(cx);
            (
                state.copilot_models.clone(),
                state.models_loading,
                state.settings.git_worktree_enabled,
            )
        };

        let Some(pr) = self.selected_pr.clone() else {
            return render_empty_pr_placeholder(&theme);
        };

        let grouped_phases = group_phases_for_render(&self.phases, &models, models_loading);
        let repo_non_empty = !self.repo_path_input.read(cx).value().trim().is_empty();
        let enabled_phases = self.phases.iter().filter(|p| p.enabled).count();
        let has_template_error = self
            .phases
            .iter()
            .any(|p| p.enabled && p.phase.template_error.is_some());
        let can_start = !self.is_reviewing
            && !self.loading_pr_details
            && repo_non_empty
            && enabled_phases > 0
            && !has_template_error;
        let can_return_to_results = self
            .active_session
            .as_ref()
            .is_some_and(|s| s.pr.id == pr.id);
        let setup_error = self
            .checkout_error
            .clone()
            .or_else(|| self.review_error.clone());

        v_flex()
            .size_full()
            .bg(theme.background)
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .p_6()
                    .gap_4()
                    .when_some(setup_error, |col, err| {
                        col.child(render_inline_error_box(err, cx))
                    })
                    .when_some(self.status_notice.clone(), |col, note| {
                        col.child(render_inline_success_box(note, cx))
                    })
                    .child(render_selected_pr_banner(
                        &pr,
                        self.loading_pr_details,
                        &theme,
                    ))
                    .child(self.render_repo_path_section(&pr, worktree_enabled, &theme, cx))
                    .child(self.render_review_options_section(&theme))
                    .child(self.render_phases_checklist_section(
                        enabled_phases,
                        grouped_phases,
                        &theme,
                        cx,
                    )),
            )
            .child(self.render_setup_footer(
                repo_non_empty,
                enabled_phases,
                has_template_error,
                can_return_to_results,
                can_start,
                &theme,
                cx,
            ))
            .into_any_element()
    }

    fn render_repo_path_section(
        &self,
        pr: &PrMetadata,
        worktree_enabled: bool,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);
        v_flex()
            .gap_1p5()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.foreground)
                    .child(format!(
                        "Locally Cloned Repo Path for \"{}\"",
                        if pr.repository_name.is_empty() {
                            "Repository"
                        } else {
                            pr.repository_name.as_str()
                        }
                    )),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.repo_path_input).disabled(self.is_reviewing)),
                    )
                    .child(
                        Button::new("pr-browse-repo")
                            .small()
                            .disabled(self.is_reviewing)
                            .icon(Icon::new(LucideIcon::FolderOpen).small())
                            .label("Browse")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.browse_repo_dir(window, cx);
                            })),
                    ),
            )
            .when(self.repo_path_modified, |col| {
                col.child(
                    h_flex()
                        .items_center()
                        .gap_1p5()
                        .text_xs()
                        .text_color(amber)
                        .child(Icon::new(LucideIcon::TriangleAlert).xsmall())
                        .child("Updated to repository root"),
                )
            })
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(if worktree_enabled {
                        "PR state will be checked out into an isolated temporary Git worktree when the review starts and cleaned up automatically."
                    } else {
                        "PR state will be checked out locally when the review starts and restored automatically when finished."
                    }),
            )
    }

    fn render_review_options_section(&self, theme: &Theme) -> impl IntoElement {
        let max_limit = max_parallelism_limit(self.cpu_count);
        v_flex()
            .p_4()
            .gap_3()
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.foreground)
                    .child(
                        Icon::new(LucideIcon::SlidersHorizontal)
                            .small()
                            .text_color(theme.primary),
                    )
                    .child("Review Configuration"),
            )
            .child(
                h_flex()
                    .gap_4()
                    .items_start()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.muted_foreground)
                                    .child("Copilot Model"),
                            )
                            .child(self.model_dropdown.clone()),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.muted_foreground)
                                    .child("Review Persona (Optional)"),
                            )
                            .child(Select::new(&self.persona_select)),
                    ),
            )
            .child(
                v_flex()
                    .gap_1p5()
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.muted_foreground)
                                    .child("Review Agent Parallelism"),
                            )
                            .when(self.cpu_count >= 4, |row| {
                                row.child(
                                    div()
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded(theme.radius)
                                        .bg(theme.secondary)
                                        .font_family(theme.mono_font_family.clone())
                                        .text_xs()
                                        .child(format!("{}x", self.max_parallelism)),
                                )
                            }),
                    )
                    .child(if self.cpu_count < 4 {
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Parallelism fixed at 1 (fewer than 4 CPU cores).")
                            .into_any_element()
                    } else {
                        v_flex()
                            .gap_1()
                            .child(Slider::new(&self.parallelism_slider).horizontal())
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(format!(
                                        "Range: 1 to {max_limit} workers (CPUs: {})",
                                        self.cpu_count
                                    )),
                            )
                            .into_any_element()
                    }),
            )
            .child(
                v_flex()
                    .gap_1p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.muted_foreground)
                            .child("Specific Instructions (Optional)"),
                    )
                    .child(Textarea::new(&self.custom_instructions_input).h(px(88.))),
            )
    }

    fn render_phases_checklist_section(
        &self,
        enabled_phases: usize,
        grouped_phases: Vec<RenderedPhaseGroup>,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let red = hsla(0.0, 0.78, 0.55, 1.0);
        let phases_dir_label = pr_reviewer_root_dir().join("phases").display().to_string();

        v_flex()
            .gap_2()
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child("Active Review Phases"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(format!("{enabled_phases}/{} enabled", self.phases.len())),
                    ),
            )
            .child(if self.phases.is_empty() {
                v_flex()
                    .p_4()
                    .gap_3()
                    .rounded(theme.radius_lg)
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.sidebar)
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(Icon::new(LucideIcon::SlidersHorizontal).small())
                            .child("Set Up Review Phases"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("No review phases found. Add Markdown phase files inside ~/.stitch/pr-reviewer/phases/ and click Check Again."),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .px_3()
                            .py_2()
                            .rounded(theme.radius)
                            .bg(theme.background)
                            .border_1()
                            .border_color(theme.border)
                            .font_family(theme.mono_font_family.clone())
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(Icon::new(LucideIcon::Folder).xsmall())
                            .child(phases_dir_label),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                Button::new("pr-empty-open-dir")
                                    .small()
                                    .icon(Icon::new(LucideIcon::FolderOpen).small())
                                    .label("Open Phases Folder")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.open_phases_folder(cx);
                                    })),
                            )
                            .child(
                                Button::new("pr-empty-check-again")
                                    .primary()
                                    .small()
                                    .icon(Icon::new(LucideIcon::RefreshCw).small())
                                    .label("Check Again")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.reload_phases(cx);
                                    })),
                            ),
                    )
                    .into_any_element()
            } else {
                v_flex()
                    .p_4()
                    .gap_3()
                    .rounded(theme.radius_lg)
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.sidebar)
                    .children(grouped_phases.into_iter().enumerate().map(|(group_idx, group)| {
                        let group_name_for_click = group.name.clone();
                        v_flex()
                            .gap_1p5()
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        Checkbox::new(("pr-group-check", group_idx))
                                            .small()
                                            .checked(group.all_checked)
                                            .disabled(group.selectable_count == 0)
                                            .label(group.name.clone())
                                            .on_click(cx.listener(move |this, next: &bool, _, cx| {
                                                this.toggle_group(&group_name_for_click, *next, cx);
                                            })),
                                    )
                                    .when(group.some_checked, |row| {
                                        row.child(
                                            div()
                                                .px_1p5()
                                                .py_0p5()
                                                .rounded(theme.radius)
                                                .bg(theme.secondary)
                                                .text_xs()
                                                .text_color(theme.muted_foreground)
                                                .child("partial"),
                                        )
                                    }),
                            )
                            .child(
                                v_flex()
                                    .pl_5()
                                    .gap_1p5()
                                    .border_l_1()
                                    .border_color(theme.border)
                                    .children(group.items.into_iter().map(|entry| {
                                        let idx = entry.original_index;
                                        let item = entry.item;
                                        let tpl_err = item.phase.template_error.clone();
                                        let phase_model = item.phase.model.clone();
                                        let missing = entry.model_missing;
                                        let matched_label = entry.matched_model_name;

                                        v_flex()
                                            .gap_0p5()
                                            .child(
                                                h_flex()
                                                    .flex_wrap()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(
                                                        Checkbox::new(("pr-phase-check", idx))
                                                            .small()
                                                            .checked(!missing && item.enabled)
                                                            .disabled(missing)
                                                            .label(item.phase.title.clone())
                                                            .on_click(cx.listener(move |this, next: &bool, _, cx| {
                                                                this.toggle_phase(idx, *next, cx);
                                                            })),
                                                    )
                                                    .when_some(phase_model, |row, model_id| {
                                                        if missing {
                                                            row.child(
                                                                div()
                                                                    .px_1p5()
                                                                    .py_0p5()
                                                                    .rounded(theme.radius)
                                                                    .border_1()
                                                                    .border_color(red.opacity(0.4))
                                                                    .bg(red.opacity(0.1))
                                                                    .font_family(theme.mono_font_family.clone())
                                                                    .text_xs()
                                                                    .text_color(red)
                                                                    .child(format!("Model not available: {model_id}")),
                                                            )
                                                        } else {
                                                            row.child(
                                                                div()
                                                                    .px_1p5()
                                                                    .py_0p5()
                                                                    .rounded(theme.radius)
                                                                    .bg(theme.secondary)
                                                                    .border_1()
                                                                    .border_color(theme.border)
                                                                    .font_family(theme.mono_font_family.clone())
                                                                    .text_xs()
                                                                    .text_color(theme.muted_foreground)
                                                                    .child(matched_label.unwrap_or(model_id)),
                                                            )
                                                        }
                                                    }),
                                            )
                                            .when_some(tpl_err, |col, err_msg| {
                                                col.child(
                                                    h_flex()
                                                        .pl_5()
                                                        .items_center()
                                                        .gap_1()
                                                        .text_xs()
                                                        .text_color(red)
                                                        .child(Icon::new(LucideIcon::CircleAlert).xsmall())
                                                        .child(err_msg),
                                                )
                                            })
                                    })),
                            )
                    }))
                    .child(div().h(px(1.)).w_full().bg(theme.border))
                    .child(
                        v_flex()
                            .gap_0p5()
                            .child(
                                Checkbox::new("pr-critic-toggle")
                                    .small()
                                    .checked(self.critic_enabled)
                                    .label("Critic")
                                    .on_click(cx.listener(|this, next: &bool, _, cx| {
                                        this.toggle_critic(*next, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .pl_6()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("Critiques and refines generated comments once all review phases finish."),
                            ),
                    )
                    .into_any_element()
            })
    }

    #[allow(clippy::too_many_arguments)]
    fn render_setup_footer(
        &self,
        repo_non_empty: bool,
        enabled_phases: usize,
        has_template_error: bool,
        can_return_to_results: bool,
        can_start: bool,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);
        let red = hsla(0.0, 0.78, 0.55, 1.0);

        h_flex()
            .items_center()
            .justify_between()
            .gap_3()
            .px_6()
            .py_3()
            .border_t_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .child(if !repo_non_empty {
                h_flex()
                    .items_center()
                    .gap_1p5()
                    .text_xs()
                    .text_color(amber)
                    .child(Icon::new(LucideIcon::TriangleAlert).xsmall())
                    .child("Select a local repository path to start.")
                    .into_any_element()
            } else if enabled_phases == 0 {
                h_flex()
                    .items_center()
                    .gap_1p5()
                    .text_xs()
                    .text_color(amber)
                    .child(Icon::new(LucideIcon::TriangleAlert).xsmall())
                    .child("Enable at least one review phase to start.")
                    .into_any_element()
            } else if has_template_error {
                h_flex()
                    .items_center()
                    .gap_1p5()
                    .text_xs()
                    .text_color(red)
                    .child(Icon::new(LucideIcon::CircleAlert).xsmall())
                    .child("Resolve phase template errors before starting.")
                    .into_any_element()
            } else {
                let critic_suffix = if self.critic_enabled { " + Critic" } else { "" };
                let worker_word = if self.max_parallelism == 1 {
                    "worker"
                } else {
                    "workers"
                };
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(format!(
                        "{enabled_phases} phase{}{critic_suffix} • {}x {worker_word}",
                        if enabled_phases == 1 { "" } else { "s" },
                        self.max_parallelism
                    ))
                    .into_any_element()
            })
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .when(can_return_to_results, |row| {
                        row.child(
                            Button::new("pr-back-to-results")
                                .ghost()
                                .small()
                                .icon(Icon::new(LucideIcon::ArrowRight).small())
                                .label("Back to Results")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.stage = ReviewerStage::Workspace;
                                    cx.notify();
                                })),
                        )
                    })
                    .child(
                        Button::new("pr-start-review")
                            .success()
                            .disabled(!can_start)
                            .icon(Icon::new(LucideIcon::Play).small())
                            .label(if self.loading_pr_details {
                                "Loading PR..."
                            } else {
                                "Start Code Review"
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.handle_start_review(window, cx);
                            })),
                    ),
            )
    }
}

fn render_empty_pr_placeholder(theme: &Theme) -> AnyElement {
    v_flex()
        .size_full()
        .p_8()
        .items_center()
        .justify_center()
        .gap_3()
        .bg(theme.background)
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(56.))
                .rounded(theme.radius_lg)
                .bg(theme.secondary)
                .text_color(theme.muted_foreground)
                .child(Icon::new(LucideIcon::GitPullRequest).large()),
        )
        .child(
            div()
                .text_base()
                .font_weight(FontWeight::SEMIBOLD)
                .child("Select a Pull Request"),
        )
        .child(
            div()
                .max_w(px(460.))
                .text_center()
                .text_sm()
                .text_color(theme.muted_foreground)
                .child("Choose a Pull Request on the left or enter a PR URL/ID manually to configure the repository, review settings, and phases."),
        )
        .into_any_element()
}

fn render_selected_pr_banner(
    pr: &PrMetadata,
    loading_pr_details: bool,
    theme: &Theme,
) -> impl IntoElement {
    v_flex()
        .p_4()
        .gap_2()
        .rounded(theme.radius_lg)
        .border_1()
        .border_color(theme.border)
        .bg(theme.sidebar)
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .px_2()
                                .py_0p5()
                                .rounded(theme.radius)
                                .bg(theme.primary.opacity(0.14))
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.primary)
                                .child(format!("PR #{}", pr.id)),
                        )
                        .when(!pr.repository_name.is_empty(), |row| {
                            row.child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded(theme.radius)
                                    .bg(theme.secondary)
                                    .border_1()
                                    .border_color(theme.border)
                                    .text_xs()
                                    .child(format!("Repo: {}", pr.repository_name)),
                            )
                        })
                        .when(loading_pr_details, |row| {
                            row.child(Spinner::new().small().color(theme.primary))
                        }),
                )
                .when_some(pr.url.clone(), |row, url| {
                    row.child(
                        Button::new("pr-open-web-setup")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(LucideIcon::ExternalLink).xsmall())
                            .label("Open")
                            .on_click(move |_, _, cx| {
                                cx.open_url(&url);
                            }),
                    )
                }),
        )
        .child(
            div()
                .text_base()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.foreground)
                .child(pr.title.clone()),
        )
        .child(
            h_flex()
                .flex_wrap()
                .items_center()
                .gap_3()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(format!("Author: {}", pr.author))
                .when(
                    !pr.source_branch.is_empty() || !pr.target_branch.is_empty(),
                    |row| {
                        row.child(
                            h_flex()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    div()
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded(theme.radius)
                                        .bg(theme.background)
                                        .border_1()
                                        .border_color(theme.border)
                                        .font_family(theme.mono_font_family.clone())
                                        .child(pr.source_branch.clone()),
                                )
                                .child(Icon::new(LucideIcon::ArrowRight).xsmall())
                                .child(
                                    div()
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded(theme.radius)
                                        .bg(theme.background)
                                        .border_1()
                                        .border_color(theme.border)
                                        .font_family(theme.mono_font_family.clone())
                                        .child(pr.target_branch.clone()),
                                ),
                        )
                    },
                ),
        )
}
