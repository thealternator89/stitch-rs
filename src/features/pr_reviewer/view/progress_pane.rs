use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Icon, Sizable as _, Theme, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div, hsla,
    prelude::FluentBuilder as _, px, relative,
};

use crate::types::{PhaseProgress, PhaseRunStatus};

use super::PrReviewerView;
use super::comment_card::render_truncated_path;
use super::state::{
    ActiveReviewSession, CHECKOUT_PHASE_ID, CRITIC_PHASE_ID, ReviewerStage, SessionCheckoutInfo,
    diff_status_style,
};

impl PrReviewerView {
    pub(super) fn render_review_progress_column(
        &self,
        session: &ActiveReviewSession,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active_phases: Vec<&PhaseProgress> = self
            .phase_progress
            .iter()
            .filter(|p| p.status != PhaseRunStatus::Skipped)
            .collect();
        let total = active_phases.len();
        let completed = active_phases
            .iter()
            .filter(|p| p.status == PhaseRunStatus::Completed)
            .count();
        let percent = (completed * 100).checked_div(total).unwrap_or(0);

        v_flex()
            .size_full()
            .p_5()
            .gap_4()
            .bg(theme.sidebar)
            .border_r_1()
            .border_color(theme.border)
            .child(render_progress_header(percent, theme))
            .child(
                div()
                    .h(px(8.))
                    .w_full()
                    .rounded(theme.radius)
                    .bg(theme.secondary)
                    .overflow_hidden()
                    .child(
                        div()
                            .h_full()
                            .w(relative(percent as f32 / 100.0))
                            .bg(theme.primary),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(render_phase_progress_list(&self.phase_progress, theme)),
            )
            .when_some(session.checkout.as_ref(), |col, checkout| {
                col.child(self.render_diff_files_panel(session, checkout, theme, cx))
            })
            .child(if self.is_reviewing {
                v_flex()
                    .gap_2()
                    .child(
                        h_flex()
                            .p_2p5()
                            .gap_2()
                            .items_center()
                            .rounded(theme.radius)
                            .bg(theme.secondary)
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(Spinner::new().small().color(theme.primary))
                            .child(div().flex_1().truncate().child(self.general_status_text())),
                    )
                    .child(
                        Button::new("pr-cancel-review")
                            .danger()
                            .small()
                            .icon(Icon::new(LucideIcon::CircleX).small())
                            .label("Cancel Review")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.handle_cancel_review(cx);
                            })),
                    )
                    .into_any_element()
            } else {
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("pr-back-to-setup")
                            .ghost()
                            .small()
                            .flex_1()
                            .icon(Icon::new(LucideIcon::SlidersHorizontal).small())
                            .label("Edit Setup")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.stage = ReviewerStage::Setup;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("pr-rerun-review")
                            .small()
                            .flex_1()
                            .icon(Icon::new(LucideIcon::RotateCw).small())
                            .label("Re-run Review")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.handle_start_review(window, cx);
                            })),
                    )
                    .into_any_element()
            })
            .into_any_element()
    }

    fn render_diff_files_panel(
        &self,
        session: &ActiveReviewSession,
        checkout: &SessionCheckoutInfo,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        v_flex()
            .pt_2()
            .border_t_1()
            .border_color(theme.border)
            .gap_2()
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.muted_foreground)
                            .child(format!("Changed Files ({})", checkout.diff_files.len())),
                    )
                    .child(
                        Button::new("pr-toggle-diff-files")
                            .ghost()
                            .xsmall()
                            .icon(
                                Icon::new(if self.show_diff_files {
                                    LucideIcon::ChevronUp
                                } else {
                                    LucideIcon::ChevronDown
                                })
                                .xsmall(),
                            )
                            .label(if self.show_diff_files { "Hide" } else { "Show" })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_diff_files = !this.show_diff_files;
                                cx.notify();
                            })),
                    ),
            )
            .when(self.show_diff_files, |inner_col| {
                inner_col.child(
                    v_flex()
                        .gap_1p5()
                        .when(!session.checkout_cleaned_up, |inner| {
                            inner.child(
                                div()
                                    .text_xs()
                                    .font_family(theme.mono_font_family.clone())
                                    .text_color(theme.muted_foreground)
                                    .truncate()
                                    .child(format!(
                                        "Working dir: {}",
                                        checkout.effective_repo_path.display()
                                    )),
                            )
                        })
                        .child(
                            v_flex()
                                .max_h(px(220.))
                                .overflow_y_scrollbar()
                                .rounded(theme.radius)
                                .border_1()
                                .border_color(theme.border)
                                .bg(theme.background)
                                .child(if checkout.diff_files.is_empty() {
                                    div()
                                        .p_3()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child("No changed files detected against target branch.")
                                        .into_any_element()
                                } else {
                                    v_flex()
                                        .children(checkout.diff_files.iter().enumerate().map(
                                            |(i, file)| {
                                                let (icon, color) =
                                                    diff_status_style(file.status, theme);
                                                h_flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap_2()
                                                    .px_2p5()
                                                    .py_1p5()
                                                    .when(i > 0, |row| {
                                                        row.border_t_1().border_color(theme.border)
                                                    })
                                                    .child(
                                                        h_flex()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .items_center()
                                                            .gap_1p5()
                                                            .text_color(color)
                                                            .child(Icon::new(icon).xsmall())
                                                            .child(
                                                                h_flex().flex_1().min_w_0().child(
                                                                    render_truncated_path(
                                                                        ("pr-diff-file-path", i),
                                                                        &file.path,
                                                                        None,
                                                                        theme.foreground,
                                                                        false,
                                                                        theme,
                                                                    ),
                                                                ),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(color)
                                                            .child(file.status.label()),
                                                    )
                                            },
                                        ))
                                        .into_any_element()
                                }),
                        ),
                )
            })
    }
}

fn render_progress_header(percent: usize, theme: &Theme) -> impl IntoElement {
    h_flex()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            h_flex()
                .items_center()
                .gap_2()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(Icon::new(LucideIcon::Bot).small().text_color(theme.primary))
                .child("Review Progress"),
        )
        .child(
            div()
                .px_2()
                .py_0p5()
                .rounded(theme.radius)
                .bg(theme.primary.opacity(0.12))
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.primary)
                .child(format!("{percent}% Complete")),
        )
}

fn render_phase_progress_list(phase_progress: &[PhaseProgress], theme: &Theme) -> impl IntoElement {
    let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);
    let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);

    v_flex()
        .gap_2()
        .children(phase_progress.iter().map(|phase| {
            let is_running = phase.status == PhaseRunStatus::Running;
            let is_completed = phase.status == PhaseRunStatus::Completed;
            let is_skipped = phase.status == PhaseRunStatus::Skipped;

            let status_icon = match phase.status {
                PhaseRunStatus::Pending => Icon::new(LucideIcon::Clock)
                    .small()
                    .text_color(theme.muted_foreground)
                    .into_any_element(),
                PhaseRunStatus::Running => Spinner::new()
                    .small()
                    .color(theme.primary)
                    .into_any_element(),
                PhaseRunStatus::Completed => Icon::new(LucideIcon::CircleCheck)
                    .small()
                    .text_color(green)
                    .into_any_element(),
                PhaseRunStatus::Skipped => Icon::new(LucideIcon::SkipForward)
                    .small()
                    .text_color(amber)
                    .into_any_element(),
            };

            let is_checkout_phase = phase.id == CHECKOUT_PHASE_ID;
            let is_critic_phase = phase.id == CRITIC_PHASE_ID;
            let is_critic_pending = is_critic_phase && phase.status == PhaseRunStatus::Pending;
            let (badge_text, badge_color) = match phase.status {
                PhaseRunStatus::Pending => (
                    if is_critic_pending {
                        "Queued".to_string()
                    } else {
                        "Pending".to_string()
                    },
                    theme.muted_foreground,
                ),
                PhaseRunStatus::Running => ("Running".to_string(), theme.primary),
                PhaseRunStatus::Completed => (
                    if is_checkout_phase {
                        "Ready".to_string()
                    } else if is_critic_phase {
                        "Done".to_string()
                    } else {
                        format!(
                            "Done ({} draft comment{})",
                            phase.comment_count,
                            if phase.comment_count == 1 { "" } else { "s" }
                        )
                    },
                    green,
                ),
                PhaseRunStatus::Skipped => ("Skipped".to_string(), amber),
            };

            let subtitle = if is_running {
                Some(phase.status_text.clone().unwrap_or_else(|| {
                    if is_checkout_phase {
                        "Preparing repository...".to_string()
                    } else {
                        "Analyzing diffs...".to_string()
                    }
                }))
            } else if (is_checkout_phase && is_completed) || is_critic_pending {
                phase.status_text.clone()
            } else if is_skipped {
                phase.reason.clone()
            } else {
                None
            };

            v_flex()
                .p_3()
                .gap_1p5()
                .rounded(theme.radius)
                .border_1()
                .border_color(if is_running {
                    theme.primary.opacity(0.45)
                } else {
                    theme.border
                })
                .bg(if is_running {
                    theme.primary.opacity(0.08)
                } else {
                    theme.background
                })
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            h_flex()
                                .flex_1()
                                .min_w_0()
                                .items_center()
                                .gap_2()
                                .child(status_icon)
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if is_completed || is_skipped {
                                            theme.muted_foreground
                                        } else {
                                            theme.foreground
                                        })
                                        .truncate()
                                        .child(phase.title.clone()),
                                ),
                        )
                        .child(
                            div()
                                .px_1p5()
                                .py_0p5()
                                .rounded(theme.radius)
                                .border_1()
                                .border_color(badge_color.opacity(0.35))
                                .bg(badge_color.opacity(0.1))
                                .font_family(theme.mono_font_family.clone())
                                .text_xs()
                                .text_color(badge_color)
                                .child(badge_text),
                        ),
                )
                .when(!phase.group.trim().is_empty(), |col| {
                    col.child(
                        div()
                            .pl_5()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(phase.group.clone()),
                    )
                })
                .when_some(subtitle, |col, sub| {
                    col.child(
                        div()
                            .pl_5()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .truncate()
                            .child(sub),
                    )
                })
        }))
}
