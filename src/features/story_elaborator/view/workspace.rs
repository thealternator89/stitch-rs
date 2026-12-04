use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Textarea;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, Theme, h_flex, v_flex,
};
use gpui_kit::{
    AnyElement, Context, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, div, hsla,
    prelude::FluentBuilder as _, px,
};

use crate::ui::components::{
    ChatSender, MarkdownView, render_chat_input, render_copilot_chat_bubble,
    render_feed_empty_spinner, render_feed_working_indicator, render_notice_banner,
    render_status_feed_pill, render_suggestion_chips, render_user_chat_bubble,
};

use super::StoryElaboratorView;
use super::state::{ElaboratorStage, FeedItem};

impl StoryElaboratorView {
    pub(super) fn render_right_pane(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let indigo = hsla(243.0 / 360.0, 0.75, 0.59, 1.0);
        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);

        let stage_pill: Option<(&'static str, Hsla)> = match self.stage {
            ElaboratorStage::Idle => None,
            ElaboratorStage::Elaborating if self.is_generating => {
                Some(("Thinking...", theme.primary))
            }
            ElaboratorStage::Elaborating if self.is_waiting_for_user => {
                Some(("Waiting for reply", indigo))
            }
            ElaboratorStage::Elaborating => Some(("Active session", theme.muted_foreground)),
            ElaboratorStage::PlanCompleted => Some(("Plan ready", green)),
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

        let body: AnyElement = match self.stage {
            ElaboratorStage::Idle => div().into_any_element(),
            ElaboratorStage::Elaborating => self.render_elaborating_stage(&theme, cx),
            ElaboratorStage::PlanCompleted => self.render_plan_completed_stage(&theme, cx),
        };

        let copied = self.copy_feedback.is_copied();

        v_flex()
            .size_full()
            .bg(theme.background)
            .child(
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
                                    .child("Elaboration Session"),
                            )
                            .when(
                                self.stage == ElaboratorStage::Elaborating && self.is_generating,
                                |row| row.child(Spinner::new().small().color(theme.primary)),
                            )
                            .when_some(stage_pill, |row, (label, color)| {
                                row.child(
                                    div()
                                        .px_2()
                                        .py_0p5()
                                        .rounded(theme.radius)
                                        .border_1()
                                        .border_color(color.opacity(0.4))
                                        .bg(color.opacity(0.1))
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(color)
                                        .child(label),
                                )
                            }),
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
                            .when(self.stage == ElaboratorStage::PlanCompleted, |row| {
                                row.child(
                                    Button::new("elab-copy-plan")
                                        .small()
                                        .icon(
                                            Icon::new(if copied {
                                                LucideIcon::Check
                                            } else {
                                                LucideIcon::Copy
                                            })
                                            .small(),
                                        )
                                        .label(if copied { "Copied!" } else { "Copy Plan" })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.copy_plan(cx);
                                        })),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .child(body),
            )
    }

    fn render_elaborating_stage(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let reply_has_text = !self.reply_input.read(cx).value().trim().is_empty();
        let can_reply = self.is_waiting_for_user && !self.is_generating;

        let mut feed_elements = Vec::with_capacity(self.feed.len());
        for item in &self.feed {
            let el = match item {
                FeedItem::Status { text } => render_status_feed_pill(text.clone(), theme),
                FeedItem::RefinedPlan {
                    uid,
                    markdown,
                    expanded,
                } => {
                    let uid_val = *uid;
                    let is_expanded = *expanded;
                    let md_text = markdown.clone();
                    v_flex()
                        .w_full()
                        .rounded(theme.radius_lg)
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.sidebar)
                        .overflow_hidden()
                        .child(
                            h_flex()
                                .items_center()
                                .justify_between()
                                .px_4()
                                .py_2p5()
                                .bg(theme.secondary.opacity(0.6))
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_2()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.foreground)
                                        .child(Icon::new(LucideIcon::ClipboardList).small())
                                        .child("Generated Plan (Refined)"),
                                )
                                .child(
                                    Button::new(("elab-toggle-plan", uid_val))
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
                                            this.toggle_feed_plan(uid_val, cx);
                                        })),
                                ),
                        )
                        .when(is_expanded, |card| {
                            card.child(
                                div()
                                    .max_h(px(280.))
                                    .overflow_y_scrollbar()
                                    .p_4()
                                    .border_t_1()
                                    .border_color(theme.border)
                                    .bg(theme.background)
                                    .child(
                                        MarkdownView::new(("elab-prev-plan", uid_val), md_text)
                                            .selectable(true),
                                    ),
                            )
                        })
                        .into_any_element()
                }
                FeedItem::Chat {
                    uid,
                    sender: ChatSender::Copilot,
                    text,
                } => render_copilot_chat_bubble("elab-msg", *uid, text.clone(), theme),
                FeedItem::Chat {
                    sender: ChatSender::User,
                    text,
                    ..
                } => render_user_chat_bubble(text.clone(), None, theme),
            };
            feed_elements.push(el);
        }

        let view_for_notice = cx.entity();

        v_flex()
            .size_full()
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .child(
                        v_flex()
                            .id("elab-feed-scroll")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.feed_scroll_handle)
                            .p_6()
                            .gap_3()
                            .when(feed_elements.is_empty(), |col| {
                                col.child(render_feed_empty_spinner(
                                    if self.fetching_ticket {
                                        "Fetching ticket details..."
                                    } else {
                                        "Initializing Copilot elaboration session..."
                                    },
                                    theme,
                                ))
                            })
                            .children(feed_elements)
                            .when(self.is_generating && !self.feed.is_empty(), |col| {
                                col.child(render_feed_working_indicator(
                                    "Copilot is working...",
                                    theme,
                                ))
                            }),
                    )
                    .vertical_scrollbar(&self.feed_scroll_handle),
            )
            .child(
                v_flex()
                    .gap_3()
                    .px_6()
                    .py_4()
                    .border_t_1()
                    .border_color(theme.border)
                    .bg(theme.sidebar)
                    .when_some(self.status_notice.clone(), |footer, note| {
                        footer.child(render_notice_banner(
                            "elab-dismiss-notice",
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
                            let chips =
                                self.current_suggestions
                                    .iter()
                                    .enumerate()
                                    .map(|(idx, sug)| {
                                        let label = sug.clone();
                                        let value = sug.clone();
                                        Button::new(("elab-suggestion", idx))
                                            .small()
                                            .disabled(self.is_generating)
                                            .label(label)
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.submit_answer(
                                                    value.clone(),
                                                    false,
                                                    window,
                                                    cx,
                                                );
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
                            .child(if self.is_generating {
                                Button::new("elab-cancel-turn")
                                    .danger()
                                    .icon(Icon::new(LucideIcon::Square).small())
                                    .label("Cancel")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.cancel_active_turn(window, cx);
                                    }))
                            } else {
                                Button::new("elab-send-answer")
                                    .primary()
                                    .disabled(!can_reply || !reply_has_text)
                                    .icon(Icon::new(LucideIcon::Send).small())
                                    .label("Send")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.submit_reply_input(window, cx);
                                    }))
                            }),
                    ),
            )
            .into_any_element()
    }

    fn render_plan_completed_stage(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);
        let red = hsla(0.0, 0.78, 0.55, 1.0);
        let refinement_non_empty = !self.refinement_input.read(cx).value().trim().is_empty();
        let view_for_notice = cx.entity();

        v_flex()
            .size_full()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scrollbar()
                    .p_6()
                    .child(
                        v_flex()
                            .gap_4()
                            .when_some(self.status_notice.clone(), |col, note| {
                                col.child(render_notice_banner(
                                    "elab-plan-dismiss-notice",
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
                            .when_some(self.plan_file_path.clone(), |col, path| {
                                col.child(
                                    h_flex()
                                        .items_center()
                                        .gap_2()
                                        .p_3()
                                        .rounded(theme.radius)
                                        .border_1()
                                        .border_color(green.opacity(0.4))
                                        .bg(green.opacity(0.08))
                                        .text_xs()
                                        .text_color(green)
                                        .child(Icon::new(LucideIcon::FileCheck).small())
                                        .child(format!("Plan saved to: {path}")),
                                )
                            })
                            .child(
                                div()
                                    .p_5()
                                    .rounded(theme.radius_lg)
                                    .border_1()
                                    .border_color(theme.border)
                                    .bg(theme.sidebar)
                                    .child(
                                        MarkdownView::new(
                                            ("elab-final-plan", self.plan_version),
                                            self.plan_markdown.clone(),
                                        )
                                        .selectable(true),
                                    ),
                            ),
                    ),
            )
            .when(self.is_refining, |pane| {
                pane.child(
                    v_flex()
                        .gap_2p5()
                        .px_6()
                        .py_4()
                        .border_t_1()
                        .border_color(theme.border)
                        .bg(theme.sidebar)
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.foreground)
                                .child("What changes would you like to make to the plan?"),
                        )
                        .child(
                            Textarea::new(&self.refinement_input)
                                .h(px(88.))
                                .disabled(self.is_posting),
                        )
                        .child(
                            h_flex()
                                .justify_end()
                                .gap_2()
                                .child(
                                    Button::new("elab-cancel-refine")
                                        .ghost()
                                        .small()
                                        .disabled(self.is_posting)
                                        .label("Cancel")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.is_refining = false;
                                            this.refinement_input.update(cx, |input, cx| {
                                                input.set_value("", window, cx);
                                            });
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("elab-submit-refine")
                                        .primary()
                                        .small()
                                        .disabled(!refinement_non_empty || self.is_posting)
                                        .label("Submit Refinement")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.submit_refinement(window, cx);
                                        })),
                                ),
                        ),
                )
            })
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .px_6()
                    .py_3()
                    .border_t_1()
                    .border_color(theme.border)
                    .bg(theme.sidebar)
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .gap_3()
                            .when_some(self.publish_feedback.clone(), |row, fb| {
                                let (color, icon, msg) = match fb {
                                    Ok(m) => (green, LucideIcon::Check, m),
                                    Err(e) => (red, LucideIcon::CircleAlert, e),
                                };
                                row.child(
                                    h_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .items_center()
                                        .gap_1p5()
                                        .text_xs()
                                        .text_color(color)
                                        .child(Icon::new(icon).small())
                                        .child(div().flex_1().min_w_0().truncate().child(msg)),
                                )
                            }),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .flex_shrink_0()
                            .when(!self.is_refining, |row| {
                                row.child(
                                    Button::new("elab-refine")
                                        .small()
                                        .disabled(self.is_posting)
                                        .icon(Icon::new(LucideIcon::Pencil).small())
                                        .label("Refine Plan")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.is_refining = true;
                                            cx.notify();
                                        })),
                                )
                            })
                            .child(
                                Button::new("elab-post-comment")
                                    .primary()
                                    .small()
                                    .disabled(self.is_posting || self.is_refining)
                                    .loading(self.is_posting)
                                    .icon(Icon::new(LucideIcon::MessageSquare).small())
                                    .label(if self.is_posting {
                                        "Posting..."
                                    } else {
                                        "Add as Comment on Ticket"
                                    })
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.post_plan_comment(window, cx);
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }
}
