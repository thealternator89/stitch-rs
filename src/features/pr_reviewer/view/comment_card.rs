use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, Theme, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, Div, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, div,
    hsla, prelude::FluentBuilder as _, px,
};

use crate::types::{CodeContextLine, ReviewComment, ReviewCommentStatus, ReviewCommentType};
use crate::ui::components::MarkdownView;

use super::PrReviewerView;
use super::state::{format_path_label, split_display_path};

impl PrReviewerView {
    pub(super) fn render_active_comment_card(
        &self,
        idx: usize,
        comment: &ReviewComment,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);
        let blue = hsla(212.0 / 360.0, 0.88, 0.56, 1.0);
        let info_surface = hsla(212.0 / 360.0, 0.70, 0.50, 0.10);

        let comment_id = comment.id.clone();
        let is_collapsed = self.collapsed_comments.contains(&comment_id);
        let is_posting = self.posting_comment_ids.contains(&comment_id);
        let is_line = comment.comment_type == ReviewCommentType::Line;
        let is_reply = comment.status == Some(ReviewCommentStatus::Reply);
        let comment_file = comment.file.as_deref().filter(|f| !f.trim().is_empty());
        let critic_badge = render_critic_status_badge(comment, is_collapsed, theme);

        if is_collapsed {
            let id_for_expand = comment_id;
            return h_flex()
                .p_2p5()
                .items_center()
                .justify_between()
                .gap_2()
                .rounded(theme.radius)
                .border_1()
                .border_color(theme.border)
                .bg(theme.sidebar)
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap_2()
                        .when_some(comment.phase.clone(), |row, phase| {
                            row.child(
                                div()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded(theme.radius)
                                    .bg(info_surface)
                                    .text_xs()
                                    .text_color(blue)
                                    .child(phase),
                            )
                        })
                        .when_some(critic_badge, |row, badge| row.child(badge))
                        .child(if comment.posted {
                            h_flex()
                                .items_center()
                                .gap_1()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(green)
                                .child(Icon::new(LucideIcon::CircleCheck).xsmall())
                                .child("Posted to PR")
                                .into_any_element()
                        } else {
                            h_flex()
                                .items_center()
                                .gap_1()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(Icon::new(LucideIcon::EyeOff).xsmall())
                                .child("Dismissed")
                                .into_any_element()
                        })
                        .when(is_line, |row| {
                            row.when_some(comment_file, |r, file| {
                                r.child(h_flex().flex_1().min_w_0().child(render_truncated_path(
                                    ("pr-comment-path-collapsed", idx),
                                    file,
                                    comment.line,
                                    theme.muted_foreground,
                                    false,
                                    theme,
                                )))
                            })
                        }),
                )
                .child(
                    Button::new(("pr-expand-comment", idx))
                        .ghost()
                        .xsmall()
                        .icon(Icon::new(LucideIcon::ChevronDown).xsmall())
                        .label("Expand")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.collapsed_comments.remove(&id_for_expand);
                            cx.notify();
                        })),
                )
                .into_any_element();
        }

        let id_for_dismiss = comment_id;
        let comment_for_post = comment.clone();
        let comment_for_edit = comment.clone();
        let md_id = SharedString::from(format!(
            "pr-comment-md-{}-{}",
            comment.id, self.comment_render_rev
        ));

        v_flex()
            .p_4()
            .gap_3()
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(theme.border)
            .when(is_line, |card| {
                card.border_l(px(4.)).border_color(theme.primary)
            })
            .bg(theme.sidebar)
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .pb_2()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        h_flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .when_some(comment.phase.clone(), |row, phase| {
                                row.child(
                                    div()
                                        .px_2()
                                        .py_0p5()
                                        .rounded(theme.radius)
                                        .bg(info_surface)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(blue)
                                        .child(phase),
                                )
                            })
                            .when_some(critic_badge, |row, badge| row.child(badge))
                            .when(!is_line, |row| {
                                row.child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child("General PR Comment"),
                                )
                            }),
                    )
                    .when_some(comment_file, |row, file| {
                        row.child(h_flex().flex_1().min_w_0().justify_end().child(
                            render_truncated_path(
                                ("pr-comment-path-expanded", idx),
                                file,
                                None,
                                theme.muted_foreground,
                                true,
                                theme,
                            ),
                        ))
                    }),
            )
            .when(
                is_line
                    && comment
                        .code_lines
                        .as_ref()
                        .is_some_and(|lines| !lines.is_empty()),
                |card| {
                    let code_lines = comment.code_lines.as_deref().unwrap_or(&[]);
                    card.child(render_code_context_block(code_lines, theme))
                },
            )
            .child(
                div()
                    .text_sm()
                    .text_color(theme.foreground)
                    .child(MarkdownView::new(md_id, comment.comment.clone()).selectable(true)),
            )
            .child(
                h_flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .pt_2()
                    .border_t_1()
                    .border_color(theme.border)
                    .child(
                        Button::new(("pr-dismiss-comment", idx))
                            .ghost()
                            .small()
                            .icon(Icon::new(LucideIcon::EyeOff).small())
                            .label("Dismiss")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.collapsed_comments.insert(id_for_dismiss.clone());
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new(("pr-edit-comment", idx))
                            .small()
                            .disabled(is_posting)
                            .icon(Icon::new(LucideIcon::SquarePen).small())
                            .label("Edit")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_edit_comment_dialog(comment_for_edit.clone(), window, cx);
                            })),
                    )
                    .child(
                        Button::new(("pr-post-comment", idx))
                            .primary()
                            .small()
                            .disabled(is_posting)
                            .loading(is_posting)
                            .icon(
                                Icon::new(if is_reply {
                                    LucideIcon::Reply
                                } else {
                                    LucideIcon::Send
                                })
                                .small(),
                            )
                            .label(match (is_posting, is_reply) {
                                (true, true) => "Replying...",
                                (true, false) => "Posting...",
                                (false, true) => "Reply",
                                (false, false) => "Post",
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.handle_post_comment(comment_for_post.clone(), None, cx);
                            })),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn render_rejected_comments_section(
        &self,
        rejected_critiqued: Vec<ReviewComment>,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let red = hsla(0.0, 0.78, 0.55, 1.0);

        v_flex()
            .mt_3()
            .pt_3()
            .border_t_1()
            .border_color(theme.border)
            .gap_2()
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.muted_foreground)
                    .child(Icon::new(LucideIcon::Ban).small().text_color(red))
                    .child(format!("Rejected Comments ({})", rejected_critiqued.len())),
            )
            .children(
                rejected_critiqued
                    .into_iter()
                    .enumerate()
                    .map(|(r_idx, comment)| {
                        let rej_id = comment.id.clone();
                        let is_expanded = self.expanded_rejected_comments.contains(&rej_id);
                        let is_line = comment.comment_type == ReviewCommentType::Line;
                        let has_code_lines = is_line
                            && comment
                                .code_lines
                                .as_ref()
                                .is_some_and(|lines| !lines.is_empty());
                        let rejected_file =
                            comment.file.as_deref().filter(|f| !f.trim().is_empty());
                        let rejected_line = if is_expanded && has_code_lines {
                            None
                        } else {
                            comment.line
                        };
                        let reason_text = comment
                            .reason
                            .clone()
                            .filter(|s| !s.trim().is_empty())
                            .unwrap_or_else(|| "Rejected".to_string());
                        let toggle_id = rej_id;
                        let md_id = SharedString::from(format!(
                            "pr-rejected-md-{}-{}",
                            comment.id, self.comment_render_rev
                        ));

                        v_flex()
                            .p_3()
                            .gap_2p5()
                            .rounded(theme.radius)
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
                                            .flex_1()
                                            .min_w_0()
                                            .flex_wrap()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                h_flex()
                                                    .items_center()
                                                    .gap_1()
                                                    .px_2()
                                                    .py_0p5()
                                                    .rounded(theme.radius)
                                                    .border_1()
                                                    .border_color(red.opacity(0.4))
                                                    .bg(red.opacity(0.1))
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(red)
                                                    .child(Icon::new(LucideIcon::CircleX).xsmall())
                                                    .child(reason_text),
                                            )
                                            .when_some(comment.phase.clone(), |row, phase| {
                                                row.child(
                                                    div()
                                                        .px_1p5()
                                                        .py_0p5()
                                                        .rounded(theme.radius)
                                                        .bg(theme.secondary)
                                                        .text_xs()
                                                        .text_color(theme.muted_foreground)
                                                        .child(phase),
                                                )
                                            })
                                            .when(is_line, |row| {
                                                row.when_some(rejected_file, |r, file| {
                                                    r.child(
                                                        render_truncated_path(
                                                            ("pr-rejected-comment-path", r_idx),
                                                            file,
                                                            rejected_line,
                                                            theme.muted_foreground,
                                                            false,
                                                            theme,
                                                        )
                                                        .max_w(px(280.)),
                                                    )
                                                })
                                            }),
                                    )
                                    .child(
                                        Button::new(("pr-toggle-rejected", r_idx))
                                            .ghost()
                                            .xsmall()
                                            .icon(
                                                Icon::new(if is_expanded {
                                                    LucideIcon::ChevronUp
                                                } else {
                                                    LucideIcon::ChevronDown
                                                })
                                                .xsmall(),
                                            )
                                            .label(if is_expanded { "Collapse" } else { "Expand" })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if this
                                                    .expanded_rejected_comments
                                                    .contains(&toggle_id)
                                                {
                                                    this.expanded_rejected_comments
                                                        .remove(&toggle_id);
                                                } else {
                                                    this.expanded_rejected_comments
                                                        .insert(toggle_id.clone());
                                                }
                                                cx.notify();
                                            })),
                                    ),
                            )
                            .when(is_expanded, |card| {
                                card.child(
                                    v_flex()
                                        .pt_2()
                                        .border_t_1()
                                        .border_color(theme.border)
                                        .gap_2()
                                        .when(has_code_lines, |inner| {
                                            let lines =
                                                comment.code_lines.as_deref().unwrap_or(&[]);
                                            inner.child(render_code_context_block(lines, theme))
                                        })
                                        .child(
                                            div().text_sm().text_color(theme.foreground).child(
                                                MarkdownView::new(md_id, comment.comment.clone())
                                                    .selectable(true),
                                            ),
                                        ),
                                )
                            })
                    }),
            )
    }
}

fn render_critic_status_badge(
    comment: &ReviewComment,
    collapsed: bool,
    theme: &Theme,
) -> Option<AnyElement> {
    let status = comment.status?;
    let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);
    let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);
    let blue = hsla(212.0 / 360.0, 0.88, 0.56, 1.0);

    let (icon, label, color) = match status {
        ReviewCommentStatus::Approved => (LucideIcon::Check, "Approved".to_string(), green),
        ReviewCommentStatus::Edited => (LucideIcon::Pencil, "Edited by Critic".to_string(), amber),
        ReviewCommentStatus::Merged => (
            LucideIcon::GitMerge,
            "Merged by Critic".to_string(),
            theme.primary,
        ),
        ReviewCommentStatus::Reply => {
            let text = match (comment.thread_id, collapsed) {
                (Some(tid), true) => format!("Reply #{tid}"),
                (Some(tid), false) => format!("Reply to Thread #{tid}"),
                (None, true) => "Reply".to_string(),
                (None, false) => "Reply by Critic".to_string(),
            };
            (LucideIcon::Reply, text, blue)
        }
        ReviewCommentStatus::Rejected => return None,
    };

    Some(
        h_flex()
            .items_center()
            .gap_1()
            .px_1p5()
            .py_0p5()
            .rounded(theme.radius)
            .border_1()
            .border_color(color.opacity(0.35))
            .bg(color.opacity(0.1))
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(color)
            .child(Icon::new(icon).xsmall())
            .child(label)
            .into_any_element(),
    )
}

fn render_code_context_block(code_lines: &[CodeContextLine], theme: &Theme) -> AnyElement {
    let code_bg = hsla(0.0, 0.0, 0.12, 1.0);
    let line_num_fg = hsla(0.0, 0.0, 0.52, 1.0);
    let code_fg = hsla(0.0, 0.0, 0.90, 1.0);
    let target_bg = hsla(54.0 / 360.0, 1.0, 0.62, 0.15);
    let target_border = hsla(54.0 / 360.0, 1.0, 0.62, 1.0);

    div()
        .w_full()
        .rounded(theme.radius)
        .border_1()
        .border_color(theme.border)
        .bg(code_bg)
        .overflow_hidden()
        .child(
            div()
                .w_full()
                .py_1p5()
                .overflow_x_scrollbar()
                .child(
                    v_flex()
                        .min_w_full()
                        .children(code_lines.iter().map(|line_obj| {
                            h_flex()
                                .min_w_full()
                                .items_center()
                                .py_0p5()
                                .pr_3()
                                .pl_1()
                                .border_l(px(3.))
                                .border_color(if line_obj.is_target {
                                    target_border
                                } else {
                                    target_border.opacity(0.0)
                                })
                                .when(line_obj.is_target, |row| row.bg(target_bg))
                                .child(
                                    h_flex()
                                        .w(px(40.))
                                        .pr_3()
                                        .justify_end()
                                        .flex_shrink_0()
                                        .font_family(theme.mono_font_family.clone())
                                        .text_xs()
                                        .text_color(line_num_fg)
                                        .child(line_obj.line.to_string()),
                                )
                                .child(
                                    div()
                                        .font_family(theme.mono_font_family.clone())
                                        .text_xs()
                                        .text_color(code_fg)
                                        .whitespace_nowrap()
                                        .child(if line_obj.text.is_empty() {
                                            " ".to_string()
                                        } else {
                                            line_obj.text.clone()
                                        }),
                                )
                        })),
                ),
        )
        .into_any_element()
}

pub(super) fn render_truncated_path(
    id: impl Into<ElementId>,
    file: &str,
    line: Option<usize>,
    text_color: Hsla,
    align_right: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let tooltip_text = SharedString::from(format_path_label(file, line));
    let (dir_prefix, tail) = split_display_path(file, line);

    h_flex()
        .id(id)
        .items_center()
        .min_w_0()
        .max_w_full()
        .overflow_hidden()
        .font_family(theme.mono_font_family.clone())
        .text_xs()
        .text_color(text_color)
        .when_some(dir_prefix, |row, dir| {
            row.child(
                div()
                    .min_w_0()
                    .flex_shrink(1.0)
                    .when(align_right, |el| el.text_right())
                    .truncate()
                    .child(dir),
            )
        })
        .child(
            div()
                .min_w_0()
                .flex_shrink_0()
                .max_w_full()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis_middle()
                .child(tail),
        )
        .tooltip(move |window, cx| Tooltip::new(tooltip_text.clone()).build(window, cx))
}
