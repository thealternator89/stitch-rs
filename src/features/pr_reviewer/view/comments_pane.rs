use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Icon, Sizable as _, Size, Theme, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div, hsla,
    prelude::FluentBuilder as _, px,
};

use crate::types::{ReviewComment, ReviewCommentStatus};
use crate::ui::components::render_inline_error_box;

use super::PrReviewerView;
use super::state::CommentViewMode;

impl PrReviewerView {
    pub(super) fn render_review_comments_column(
        &self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let red = hsla(0.0, 0.78, 0.55, 1.0);
        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);
        let blue = hsla(212.0 / 360.0, 0.88, 0.56, 1.0);
        let info_surface = hsla(212.0 / 360.0, 0.70, 0.50, 0.10);

        let token_summary = self.last_usage.as_ref().map(|u| {
            format!(
                "{} in / {} out / {} cached tokens",
                u.input_tokens, u.output_tokens, u.cache_read_tokens
            )
        });

        let active_critiqued: Vec<ReviewComment> = self
            .critiqued_comments
            .iter()
            .filter(|c| c.status != Some(ReviewCommentStatus::Rejected))
            .cloned()
            .collect();
        let rejected_critiqued: Vec<ReviewComment> = self
            .critiqued_comments
            .iter()
            .filter(|c| c.status == Some(ReviewCommentStatus::Rejected))
            .cloned()
            .collect();

        let displayed_comments: Vec<ReviewComment> =
            if self.has_critiqued && self.comment_view_mode == CommentViewMode::Critiqued {
                active_critiqued.clone()
            } else {
                self.comments.clone()
            };

        let show_rejected_section = self.has_critiqued
            && self.comment_view_mode == CommentViewMode::Critiqued
            && !rejected_critiqued.is_empty();

        v_flex()
            .size_full()
            .p_5()
            .gap_3()
            .bg(theme.background)
            .child(self.render_comments_header(
                displayed_comments.len(),
                active_critiqued.len(),
                theme,
                cx,
            ))
            .when_some(self.review_error.clone(), |col, err| {
                col.child(render_inline_error_box(err, cx))
            })
            .when_some(self.post_error.clone(), |col, err| {
                col.child(
                    h_flex()
                        .p_3()
                        .gap_2()
                        .items_center()
                        .rounded(theme.radius)
                        .border_1()
                        .border_color(red.opacity(0.4))
                        .bg(red.opacity(0.08))
                        .text_xs()
                        .text_color(red)
                        .child(Icon::new(LucideIcon::CircleAlert).small())
                        .child(div().flex_1().child(err))
                        .child(
                            Button::new("pr-dismiss-post-error")
                                .ghost()
                                .xsmall()
                                .icon(Icon::new(LucideIcon::X).xsmall())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.post_error = None;
                                    cx.notify();
                                })),
                        ),
                )
            })
            .when(self.is_reviewing && !self.comments.is_empty(), |col| {
                col.child(
                    h_flex()
                        .px_3()
                        .py_2()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .rounded(theme.radius)
                        .border_1()
                        .border_color(blue.opacity(0.35))
                        .bg(info_surface)
                        .text_xs()
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .text_color(blue)
                                .child(Spinner::new().small().color(blue))
                                .child(format!("Status: {}", self.general_status_text())),
                        )
                        .when_some(self.last_status_time.clone(), |row, t| {
                            row.child(
                                div()
                                    .font_family(theme.mono_font_family.clone())
                                    .text_color(theme.muted_foreground)
                                    .child(format!("Last update: {t}")),
                            )
                        }),
                )
            })
            .when(
                !self.is_reviewing && self.has_reviewed && !self.comments.is_empty(),
                |col| {
                    let complete_label = if self.has_critiqued {
                        "Review complete • Critic phase completed"
                    } else {
                        "Review complete"
                    };
                    col.child(
                        h_flex()
                            .px_3()
                            .py_2()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .rounded(theme.radius)
                            .border_1()
                            .border_color(green.opacity(0.35))
                            .bg(green.opacity(0.08))
                            .text_xs()
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .text_color(green)
                                    .child(Icon::new(LucideIcon::CircleCheck).small())
                                    .child(complete_label),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_3()
                                    .text_color(theme.muted_foreground)
                                    .when_some(token_summary.clone(), |row, summary| {
                                        row.child(summary)
                                    })
                                    .when_some(self.last_status_time.clone(), |row, t| {
                                        row.child(
                                            div()
                                                .font_family(theme.mono_font_family.clone())
                                                .child(format!("Completed at: {t}")),
                                        )
                                    }),
                            ),
                    )
                },
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(if displayed_comments.is_empty() && !show_rejected_section {
                        self.render_empty_comments_state(token_summary, theme)
                    } else {
                        v_flex()
                            .gap_3()
                            .when(displayed_comments.is_empty() && show_rejected_section, |col| {
                                col.child(
                                    v_flex()
                                        .p_4()
                                        .items_center()
                                        .gap_1()
                                        .rounded(theme.radius)
                                        .border_1()
                                        .border_color(theme.border)
                                        .bg(theme.sidebar)
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child("No active comments remaining"),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.muted_foreground)
                                                .child("All draft comments were rejected by the AI Critic. Inspect rejected comments below or switch to Unvalidated."),
                                        ),
                                )
                            })
                            .children(displayed_comments.iter().enumerate().map(|(idx, comment)| {
                                self.render_active_comment_card(idx, comment, theme, cx)
                            }))
                            .when(show_rejected_section, |col| {
                                col.child(self.render_rejected_comments_section(
                                    rejected_critiqued,
                                    theme,
                                    cx,
                                ))
                            })
                            .into_any_element()
                    }),
            )
            .into_any_element()
    }

    fn render_comments_header(
        &self,
        displayed_count: usize,
        active_critiqued_count: usize,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        h_flex()
            .items_center()
            .justify_between()
            .flex_wrap()
            .gap_2()
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(
                        Icon::new(LucideIcon::MessagesSquare)
                            .small()
                            .text_color(theme.primary),
                    )
                    .child(format!("Review Comments ({displayed_count})")),
            )
            .when(self.has_critiqued, |row| {
                let is_crit_mode = self.comment_view_mode == CommentViewMode::Critiqued;
                let crit_btn = Button::new("pr-mode-critiqued")
                    .small()
                    .icon(Icon::new(LucideIcon::UserCheck).small())
                    .label(format!("Critiqued ({active_critiqued_count})"));
                let crit_btn = if is_crit_mode {
                    crit_btn.primary()
                } else {
                    crit_btn.ghost()
                };

                let raw_btn = Button::new("pr-mode-unvalidated")
                    .small()
                    .icon(Icon::new(LucideIcon::List).small())
                    .label(format!("Unvalidated ({})", self.comments.len()));
                let raw_btn = if !is_crit_mode {
                    raw_btn.primary()
                } else {
                    raw_btn.ghost()
                };

                row.child(
                    h_flex()
                        .items_center()
                        .gap_1()
                        .p_0p5()
                        .rounded(theme.radius)
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.sidebar)
                        .child(crit_btn.on_click(cx.listener(|this, _, _, cx| {
                            this.comment_view_mode = CommentViewMode::Critiqued;
                            cx.notify();
                        })))
                        .child(raw_btn.on_click(cx.listener(|this, _, _, cx| {
                            this.comment_view_mode = CommentViewMode::Unvalidated;
                            cx.notify();
                        }))),
                )
            })
    }

    fn render_empty_comments_state(
        &self,
        token_summary: Option<String>,
        theme: &Theme,
    ) -> AnyElement {
        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);

        v_flex()
            .size_full()
            .min_h(px(280.))
            .items_center()
            .justify_center()
            .gap_2()
            .p_6()
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .child(if self.is_reviewing {
                v_flex()
                    .items_center()
                    .gap_2()
                    .child(Spinner::new().color(theme.primary))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.general_status_text()),
                    )
                    .when_some(self.last_status_time.clone(), |col, t| {
                        col.child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(format!("Last update: {t}")),
                        )
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(if self.is_preparing_checkout {
                                "Fetching PR state and setting up the repository. Review phases will begin automatically."
                            } else {
                                "Copilot is analyzing the repository. Comments will appear here as they are generated."
                            }),
                    )
                    .into_any_element()
            } else if self.has_reviewed {
                v_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Icon::new(LucideIcon::CircleCheck)
                            .with_size(Size::Large)
                            .text_color(green),
                    )
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(green)
                            .child("Review complete"),
                    )
                    .when_some(token_summary, |col, summary| {
                        col.child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(summary),
                        )
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("No comments were suggested."),
                    )
                    .into_any_element()
            } else {
                v_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Icon::new(LucideIcon::MessagesSquare)
                            .with_size(Size::Large)
                            .text_color(theme.muted_foreground),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("No comments generated yet"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Configure instructions on the left and click \"Start Code Review\" to begin."),
                    )
                    .into_any_element()
            })
            .into_any_element()
    }
}
