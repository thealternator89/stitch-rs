use std::sync::Arc;

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, Size, WindowExt as _, h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, Context, FontWeight, ParentElement as _, Styled as _, Window, div, hsla,
    prelude::FluentBuilder as _, px,
};

use crate::infrastructure::runtime::spawn_tokio;
use crate::types::{
    PostPrCommentRequest, ReviewComment, ReviewCommentStatus, ReviewCommentType,
};

use super::PrReviewerView;

impl PrReviewerView {
    pub(super) fn handle_post_comment(
        &mut self,
        comment: ReviewComment,
        edited_text: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self.active_session.as_ref() else {
            return;
        };
        if self.posting_comment_ids.contains(&comment.id) {
            return;
        }

        let final_text = edited_text.unwrap_or_else(|| comment.comment.clone());
        if final_text.trim().is_empty() {
            self.post_error = Some("Comment text cannot be empty.".to_string());
            cx.notify();
            return;
        }

        let is_edited = final_text != comment.comment;
        let original_text = comment.comment.clone();
        let original_file = comment.file.clone();
        let original_line = comment.line;
        let request = PostPrCommentRequest {
            comment_type: comment.comment_type,
            file: comment.file.clone(),
            line: comment.line,
            line_length: comment.target_line_length(),
            comment: final_text.clone(),
            edited: is_edited,
            thread_id: comment.thread_id,
        };

        let pr_identifier = self.pr_identifier_for_post(session, cx);
        let repo_path = session.repo_path.clone();
        let settings = self.app_state.read(cx).settings.clone();
        let pr_service = Arc::clone(&self.pr_service);
        let comment_id = comment.id.clone();

        self.post_error = None;
        self.posting_comment_ids.insert(comment_id.clone());
        let post_gen = self.post_gen;
        cx.notify();

        let view = cx.entity();
        cx.spawn(async move |_, cx| {
            let res = spawn_tokio(async move {
                pr_service
                    .post_pr_comment(&repo_path, &pr_identifier, &request, &settings)
                    .await
            })
            .await;

            view.update(cx, |this, cx| {
                if this.post_gen != post_gen {
                    return;
                }
                this.posting_comment_ids.remove(&comment_id);
                match res {
                    Ok(Ok(())) => {
                        let mark_posted = |list: &mut Vec<ReviewComment>| {
                            for existing in list.iter_mut() {
                                if existing.id == comment_id
                                    || (existing.comment == original_text
                                        && existing.file == original_file
                                        && existing.line == original_line)
                                {
                                    existing.comment = final_text.clone();
                                    existing.posted = true;
                                }
                            }
                        };
                        mark_posted(&mut this.comments);
                        mark_posted(&mut this.critiqued_comments);
                        if is_edited {
                            this.comment_render_rev = this.comment_render_rev.wrapping_add(1);
                        }
                        this.collapsed_comments.insert(comment_id);
                        if let Some(sid) = this.last_db_session_id {
                            this.app_state.update(cx, |state, cx| {
                                state.increment_pr_comment_push_for_session(sid, cx);
                                cx.notify();
                            });
                        }
                    }
                    Ok(Err(err)) | Err(err) => {
                        this.post_error = Some(format!("Failed to post PR comment: {err}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn open_edit_comment_dialog(
        &mut self,
        comment: ReviewComment,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.entity();
        let initial_text = comment.comment.clone();
        let is_reply = comment.status == Some(ReviewCommentStatus::Reply);
        let textarea = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Write your comment here...")
                .default_value(initial_text)
        });
        let file_label = match (comment.comment_type, comment.file.as_deref(), comment.line) {
            (ReviewCommentType::Line, Some(f), Some(l)) => Some(format!("{f}:{l}")),
            _ => None,
        };
        let thread_label = comment
            .thread_id
            .filter(|_| is_reply)
            .map(|tid| format!("Reply to Thread #{tid}"));

        window.open_dialog(cx, move |dialog, _window, cx| {
            let theme = cx.theme();
            let textarea_for_body = textarea.clone();
            let textarea_for_post = textarea.clone();
            let view_for_post = view.clone();
            let comment_for_post = comment.clone();

            dialog
                .w(px(640.))
                .overlay_closable(true)
                .close_button(true)
                .title(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(Icon::new(LucideIcon::SquarePen).with_size(Size::Medium))
                        .child(if is_reply {
                            "Edit Reply"
                        } else {
                            "Edit Comment"
                        }),
                )
                .child(
                    v_flex()
                        .gap_3()
                        .when_some(thread_label.clone().or(file_label.clone()), |col, loc| {
                            col.child(
                                div()
                                    .px_2p5()
                                    .py_1()
                                    .rounded(theme.radius)
                                    .bg(theme.sidebar)
                                    .border_1()
                                    .border_color(theme.border)
                                    .font_family(theme.mono_font_family.clone())
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(loc),
                            )
                        })
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.muted_foreground)
                                .child("Comment Content (Markdown Supported)"),
                        )
                        .child(Textarea::new(&textarea_for_body).h(px(240.))),
                )
                .footer(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("pr-edit-comment-cancel")
                                .ghost()
                                .label("Cancel")
                                .on_click(|_, window, cx| {
                                    window.close_dialog(cx);
                                }),
                        )
                        .child(
                            Button::new("pr-edit-comment-post")
                                .primary()
                                .icon(
                                    Icon::new(if is_reply {
                                        LucideIcon::Reply
                                    } else {
                                        LucideIcon::Send
                                    })
                                    .small(),
                                )
                                .label(if is_reply { "Reply" } else { "Post" })
                                .on_click(move |_, window, cx| {
                                    let updated_text =
                                        textarea_for_post.read(cx).value().to_string();
                                    window.close_dialog(cx);
                                    view_for_post.update(cx, |this, cx| {
                                        this.handle_post_comment(
                                            comment_for_post.clone(),
                                            Some(updated_text),
                                            cx,
                                        );
                                    });
                                }),
                        ),
                )
        });
    }
}

pub(super) fn open_dirty_repo_dialog(message: String, window: &mut Window, cx: &mut App) {
    let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);
    let muted_fg = cx.theme().muted_foreground;

    window.open_dialog(cx, move |dialog, _window, _cx| {
        dialog
            .w(px(520.))
            .overlay_closable(true)
            .close_button(true)
            .title(
                h_flex()
                    .items_center()
                    .gap_2()
                    .text_color(amber)
                    .child(Icon::new(LucideIcon::TriangleAlert).with_size(Size::Medium))
                    .child("Local Repository Is Dirty"),
            )
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .child("The local Git repository has uncommitted changes. Commit, stash, or revert your local changes (or enable Git Worktree Support in Settings > General) before checking out this Pull Request."),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted_fg)
                            .child(message.clone()),
                    ),
            )
            .footer(
                h_flex().w_full().justify_end().child(
                    Button::new("pr-dirty-dismiss")
                        .primary()
                        .label("Dismiss")
                        .on_click(|_, window, cx| {
                            window.close_dialog(cx);
                        }),
                ),
            )
    });
}
