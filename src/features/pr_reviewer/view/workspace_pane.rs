use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div, hsla,
    prelude::FluentBuilder as _, px,
};

use super::PrReviewerView;
use super::state::{ActiveReviewSession, ReviewerStage};

impl PrReviewerView {
    pub(super) fn render_workspace_view(
        &self,
        session: &ActiveReviewSession,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let pr_url = session.pr.url.clone();
        let red = hsla(0.0, 0.78, 0.55, 1.0);
        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);
        let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);
        let chevron = if self.context_expanded {
            LucideIcon::ChevronUp
        } else {
            LucideIcon::ChevronDown
        };
        let needs_recovery_cleanup =
            !self.is_reviewing && session.checkout.is_some() && !session.checkout_cleaned_up;

        v_flex()
            .size_full()
            .bg(theme.background)
            .child(
                v_flex()
                    .w_full()
                    .border_b_1()
                    .border_color(theme.border)
                    .bg(theme.sidebar)
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .gap_4()
                            .px_6()
                            .py_3()
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1()
                                    .child(
                                        h_flex()
                                            .flex_wrap()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(theme.primary)
                                                    .child(format!("PR #{}", session.pr.id)),
                                            )
                                            .when(!session.pr.repository_name.is_empty(), |row| {
                                                row.child(
                                                    div()
                                                        .px_1p5()
                                                        .py_0p5()
                                                        .rounded(theme.radius)
                                                        .bg(theme.secondary)
                                                        .font_family(theme.mono_font_family.clone())
                                                        .text_xs()
                                                        .child(session.pr.repository_name.clone()),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(theme.muted_foreground)
                                                    .child(format!("By {}", session.pr.author)),
                                            )
                                            .child(
                                                div()
                                                    .px_1p5()
                                                    .py_0p5()
                                                    .rounded(theme.radius)
                                                    .border_1()
                                                    .border_color(theme.border)
                                                    .bg(theme.background)
                                                    .font_family(theme.mono_font_family.clone())
                                                    .text_xs()
                                                    .child(format!(
                                                        "{} -> {}",
                                                        session.pr.source_branch,
                                                        session.pr.target_branch
                                                    )),
                                            )
                                            .child(if let Some(ref checkout) = session.checkout {
                                                let short_sha: String =
                                                    checkout.commit_sha.chars().take(8).collect();
                                                h_flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .px_1p5()
                                                            .py_0p5()
                                                            .rounded(theme.radius)
                                                            .bg(theme.secondary)
                                                            .font_family(
                                                                theme.mono_font_family.clone(),
                                                            )
                                                            .text_xs()
                                                            .text_color(theme.muted_foreground)
                                                            .child(short_sha),
                                                    )
                                                    .child(
                                                        div()
                                                            .px_1p5()
                                                            .py_0p5()
                                                            .rounded(theme.radius)
                                                            .border_1()
                                                            .border_color(
                                                                if session.checkout_cleaned_up {
                                                                    theme.border
                                                                } else if checkout.using_worktree {
                                                                    green.opacity(0.4)
                                                                } else {
                                                                    amber.opacity(0.4)
                                                                },
                                                            )
                                                            .bg(if session.checkout_cleaned_up {
                                                                theme.secondary
                                                            } else if checkout.using_worktree {
                                                                green.opacity(0.1)
                                                            } else {
                                                                amber.opacity(0.1)
                                                            })
                                                            .text_xs()
                                                            .text_color(
                                                                if session.checkout_cleaned_up {
                                                                    theme.muted_foreground
                                                                } else if checkout.using_worktree {
                                                                    green
                                                                } else {
                                                                    amber
                                                                },
                                                            )
                                                            .child(
                                                                if session.checkout_cleaned_up {
                                                                    "Checkout Cleaned"
                                                                } else if checkout.using_worktree {
                                                                    "Worktree"
                                                                } else {
                                                                    "Local Checkout"
                                                                },
                                                            ),
                                                    )
                                                    .into_any_element()
                                            } else {
                                                h_flex()
                                                    .items_center()
                                                    .gap_1p5()
                                                    .px_1p5()
                                                    .py_0p5()
                                                    .rounded(theme.radius)
                                                    .border_1()
                                                    .border_color(theme.primary.opacity(0.35))
                                                    .bg(theme.primary.opacity(0.08))
                                                    .text_xs()
                                                    .text_color(theme.primary)
                                                    .child(
                                                        Spinner::new()
                                                            .xsmall()
                                                            .color(theme.primary),
                                                    )
                                                    .child("Preparing repository...")
                                                    .into_any_element()
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .truncate()
                                            .child(session.pr.title.clone()),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .flex_shrink_0()
                                    .when_some(pr_url, |row, url| {
                                        row.child(
                                            Button::new("pr-open-web-collapsed")
                                                .ghost()
                                                .small()
                                                .icon(Icon::new(LucideIcon::ExternalLink).small())
                                                .label("Open")
                                                .on_click(move |_, _, cx| {
                                                    cx.open_url(&url);
                                                }),
                                        )
                                    })
                                    .child(
                                        Button::new("pr-toggle-context-details")
                                            .ghost()
                                            .small()
                                            .icon(Icon::new(chevron).small())
                                            .label(if self.context_expanded {
                                                "Hide Details"
                                            } else {
                                                "Details"
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.context_expanded = !this.context_expanded;
                                                cx.notify();
                                            })),
                                    )
                                    .when(needs_recovery_cleanup, |row| {
                                        row.child(
                                            Button::new("pr-cleanup-checkout")
                                                .ghost()
                                                .small()
                                                .icon(Icon::new(LucideIcon::RotateCcw).small())
                                                .label("Clean Checkout")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.handle_cleanup_checkout(cx);
                                                })),
                                        )
                                    })
                                    .when(self.is_reviewing, |row| {
                                        row.child(
                                            Button::new("pr-header-cancel-review")
                                                .danger()
                                                .small()
                                                .icon(Icon::new(LucideIcon::CircleX).small())
                                                .label("Cancel")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.handle_cancel_review(cx);
                                                })),
                                        )
                                    })
                                    .when(!self.is_reviewing, |row| {
                                        row.child(
                                            Button::new("pr-header-rerun")
                                                .ghost()
                                                .small()
                                                .icon(Icon::new(LucideIcon::RotateCw).small())
                                                .label("Re-run")
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.handle_start_review(window, cx);
                                                })),
                                        )
                                        .child(
                                            Button::new("pr-edit-setup")
                                                .small()
                                                .icon(
                                                    Icon::new(LucideIcon::SlidersHorizontal)
                                                        .small(),
                                                )
                                                .label("Edit Setup")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.stage = ReviewerStage::Setup;
                                                    cx.notify();
                                                })),
                                        )
                                    }),
                            ),
                    )
                    .when(self.context_expanded, |bar| {
                        let instr = session.custom_instructions.trim().to_string();
                        bar.child(
                            v_flex()
                                .gap_2()
                                .px_6()
                                .py_3()
                                .border_t_1()
                                .border_color(theme.border)
                                .bg(theme.background)
                                .child(
                                    h_flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_4()
                                        .text_xs()
                                        .child(
                                            h_flex()
                                                .items_center()
                                                .gap_1p5()
                                                .child(
                                                    div()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(theme.muted_foreground)
                                                        .child("Repository:"),
                                                )
                                                .child(
                                                    div()
                                                        .font_family(theme.mono_font_family.clone())
                                                        .text_color(theme.foreground)
                                                        .child(
                                                            session.repo_path.display().to_string(),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            h_flex()
                                                .items_center()
                                                .gap_1p5()
                                                .child(
                                                    div()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(theme.muted_foreground)
                                                        .child("Model:"),
                                                )
                                                .child(
                                                    div()
                                                        .font_family(theme.mono_font_family.clone())
                                                        .text_color(theme.foreground)
                                                        .child(session.model.clone()),
                                                ),
                                        )
                                        .child(
                                            h_flex()
                                                .items_center()
                                                .gap_1p5()
                                                .child(
                                                    div()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(theme.muted_foreground)
                                                        .child("Parallelism:"),
                                                )
                                                .child(
                                                    div()
                                                        .font_family(theme.mono_font_family.clone())
                                                        .text_color(theme.foreground)
                                                        .child(format!("{}x", session.parallelism)),
                                                ),
                                        )
                                        .when(session.persona != "None", |row| {
                                            row.child(
                                                h_flex()
                                                    .items_center()
                                                    .gap_1p5()
                                                    .child(
                                                        div()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(theme.muted_foreground)
                                                            .child("Persona:"),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_color(theme.foreground)
                                                            .child(session.persona.clone()),
                                                    ),
                                            )
                                        }),
                                )
                                .when(!instr.is_empty(), |col| {
                                    col.child(
                                        h_flex()
                                            .items_start()
                                            .gap_1p5()
                                            .text_xs()
                                            .child(
                                                div()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme.muted_foreground)
                                                    .child("Instructions:"),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .text_color(theme.foreground)
                                                    .child(instr),
                                            ),
                                    )
                                }),
                        )
                    }),
            )
            .when_some(self.checkout_error.clone(), |col, err| {
                col.child(
                    h_flex()
                        .mx_6()
                        .mt_3()
                        .p_3()
                        .gap_2()
                        .items_start()
                        .rounded(theme.radius)
                        .border_1()
                        .border_color(red.opacity(0.4))
                        .bg(red.opacity(0.08))
                        .text_xs()
                        .text_color(red)
                        .child(Icon::new(LucideIcon::CircleAlert).small())
                        .child(div().flex_1().child(err)),
                )
            })
            .child(
                div().flex_1().min_h_0().w_full().child(
                    h_resizable("pr-reviewer-workspace-split")
                        .child(
                            resizable_panel()
                                .size(px(370.))
                                .size_range(px(300.)..px(520.))
                                .child(self.render_review_progress_column(session, &theme, cx)),
                        )
                        .child(
                            resizable_panel().child(self.render_review_comments_column(&theme, cx)),
                        ),
                ),
            )
            .into_any_element()
    }
}
