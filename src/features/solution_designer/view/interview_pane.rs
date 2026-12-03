use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, Theme, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, hsla, prelude::FluentBuilder as _,
};

use crate::ui::components::{
    ChatSender, render_active_error_banner, render_chat_input, render_copilot_chat_bubble,
    render_feed_empty_spinner, render_feed_working_indicator, render_notice_banner,
    render_status_feed_pill, render_suggestion_chips, render_user_chat_bubble,
};

use super::SolutionDesignerView;
use super::state::{ActiveSessionContext, FeedItem};

impl SolutionDesignerView {
    pub(super) fn render_interview_pane(
        &self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let reply_has_text = !self.reply_input.read(cx).value().trim().is_empty();
        let can_reply = self.is_waiting_for_user && !self.is_generating;
        let view_for_dismiss = cx.entity();

        v_flex()
            .size_full()
            .bg(theme.background)
            .child(self.render_interview_header(can_reply, theme, cx))
            .when_some(self.validation_error.clone(), |col, err| {
                col.child(render_active_error_banner(
                    "sd-dismiss-interview-error",
                    err,
                    move |_, cx| {
                        view_for_dismiss.update(cx, |this, cx| {
                            this.validation_error = None;
                            cx.notify();
                        });
                    },
                    cx,
                ))
            })
            .child(self.render_interview_feed(theme))
            .child(self.render_interview_footer(can_reply, reply_has_text, theme, cx))
            .into_any_element()
    }

    fn render_interview_header(
        &self,
        can_reply: bool,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let indigo = hsla(243.0 / 360.0, 0.75, 0.59, 1.0);
        let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);

        let title = self
            .active_session
            .as_ref()
            .map(ActiveSessionContext::label)
            .unwrap_or_else(|| "Design Session".to_string());

        let (pill_label, pill_color) = if self.pending_pause_save && self.is_generating {
            ("Saving progress...", amber)
        } else if self.is_generating {
            ("Working...", theme.primary)
        } else if self.is_waiting_for_user {
            ("Waiting for reply", indigo)
        } else {
            ("Active", theme.muted_foreground)
        };

        let usage_summary = self.cumulative_usage.as_ref().and_then(|u| {
            if u.input_tokens == 0 && u.output_tokens == 0 {
                return None;
            }
            let model_suffix = u
                .model
                .as_deref()
                .map(|m| format!(" • {m}"))
                .unwrap_or_default();
            Some(format!(
                "{} in / {} out{model_suffix}",
                u.input_tokens, u.output_tokens
            ))
        });

        h_flex()
            .items_center()
            .justify_between()
            .px_6()
            .py_3()
            .border_b_1()
            .border_color(theme.border)
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(Icon::new(LucideIcon::MessageSquareText).small())
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .when(self.is_generating, |row| {
                        row.child(Spinner::new().small().color(theme.primary))
                    })
                    .child(
                        div()
                            .px_2()
                            .py_0p5()
                            .rounded(theme.radius)
                            .border_1()
                            .border_color(pill_color.opacity(0.4))
                            .bg(pill_color.opacity(0.1))
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(pill_color)
                            .child(pill_label),
                    ),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_3()
                    .when_some(usage_summary, |row, summary| {
                        row.child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(summary),
                        )
                    })
                    .child(
                        Button::new("sd-pause-and-save")
                            .small()
                            .disabled(!can_reply)
                            .icon(Icon::new(LucideIcon::Save).small())
                            .label("Save & Pause")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.pause_and_save_session(window, cx);
                            })),
                    )
                    .child(
                        Button::new("sd-cancel-interview")
                            .ghost()
                            .small()
                            .icon(Icon::new(LucideIcon::X).small())
                            .label("End Session")
                            .on_click(cx.listener(|this, _, window, cx| {
                                if this.feed.is_empty() {
                                    this.cancel_interview(window, cx);
                                } else {
                                    let detail = if this.is_generating {
                                        "A Copilot design turn is currently running. Ending now will cancel it and discard the current in-memory Q&A transcript (saved Markdown files on disk are kept)."
                                    } else {
                                        "Ending the session will discard the current in-memory Q&A transcript. Use Save & Pause to write your progress as an Active draft before closing."
                                    };
                                    this.open_leave_interview_modal(
                                        "Discard Session",
                                        detail.to_string(),
                                        window,
                                        cx,
                                        |this, window, cx| {
                                            this.cancel_interview(window, cx);
                                        },
                                    );
                                }
                            })),
                    ),
            )
    }

    fn render_interview_feed(&self, theme: &Theme) -> impl IntoElement {
        let feed_elements: Vec<AnyElement> = self
            .feed
            .iter()
            .map(|item| match item {
                FeedItem::Status(text) => render_status_feed_pill(text.clone(), theme),
                FeedItem::Chat {
                    uid,
                    sender: ChatSender::Copilot,
                    text,
                    ..
                } => render_copilot_chat_bubble("sd-msg", *uid, text.clone(), theme),
                FeedItem::Chat {
                    sender: ChatSender::User,
                    text,
                    attachment_label,
                    ..
                } => render_user_chat_bubble(text.clone(), attachment_label.clone(), theme),
            })
            .collect();

        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .child(
                v_flex()
                    .id("sd-feed-scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.feed_scroll_handle)
                    .p_6()
                    .gap_3()
                    .when(feed_elements.is_empty(), |col| {
                        col.child(render_feed_empty_spinner(
                            "Starting Solution Designer session...",
                            theme,
                        ))
                    })
                    .children(feed_elements)
                    .when(self.is_generating && !self.feed.is_empty(), |col| {
                        col.child(render_feed_working_indicator(
                            if self.pending_pause_save {
                                "Saving progress to disk..."
                            } else {
                                "Copilot is working..."
                            },
                            theme,
                        ))
                    }),
            )
            .vertical_scrollbar(&self.feed_scroll_handle)
    }

    fn render_interview_footer(
        &self,
        can_reply: bool,
        reply_has_text: bool,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let view_for_notice = cx.entity();

        v_flex()
            .gap_3()
            .px_6()
            .py_4()
            .border_t_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .when_some(self.status_notice.clone(), |footer, note| {
                footer.child(render_notice_banner(
                    "sd-dismiss-notice",
                    note,
                    move |_, cx| {
                        view_for_notice.update(cx, |this, cx| {
                            this.status_notice = None;
                            cx.notify();
                        });
                    },
                    cx,
                ))
            })
            .when(
                self.is_waiting_for_user && !self.current_suggestions.is_empty(),
                |footer| {
                    let chips = self.current_suggestions.iter().enumerate().map(|(idx, sug)| {
                        let value = sug.clone();
                        Button::new(("sd-suggestion", idx))
                            .small()
                            .disabled(self.is_generating)
                            .label(sug.clone())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.submit_answer(value.clone(), false, window, cx);
                            }))
                    });
                    footer.child(render_suggestion_chips(chips, theme))
                },
            )
            .child(
                h_flex()
                    .items_end()
                    .gap_2()
                    .child(render_chat_input(&self.reply_input, !can_reply))
                    .child(
                        Button::new("sd-proceed")
                            .small()
                            .disabled(!can_reply)
                            .label("Proceed")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.submit_answer(
                                    "Proceed with your recommended options, write the markdown file(s) to disk, and emit the complete signal."
                                        .to_string(),
                                    false,
                                    window,
                                    cx,
                                );
                            })),
                    )
                    .child(if self.is_generating {
                        Button::new("sd-cancel-turn")
                            .danger()
                            .icon(Icon::new(LucideIcon::Square).small())
                            .label("Cancel")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.cancel_active_turn(window, cx);
                            }))
                    } else {
                        Button::new("sd-send-answer")
                            .primary()
                            .disabled(!can_reply || !reply_has_text)
                            .icon(Icon::new(LucideIcon::Send).small())
                            .label("Send")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.submit_reply_input(window, cx);
                            }))
                    }),
            )
    }
}
