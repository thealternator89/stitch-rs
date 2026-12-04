use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Textarea;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, Theme, h_flex, v_flex,
};
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, hsla, prelude::FluentBuilder as _, px,
};

use crate::ui::components::{
    ChatSender, MarkdownView, display_repo_name, render_chat_input, render_context_pill,
    render_copilot_chat_bubble, render_feed_empty_spinner, render_feed_working_indicator,
    render_notice_banner, render_status_feed_pill, render_suggestion_chips,
    render_user_chat_bubble, summarize_single_line,
};

use super::CodeExplainerView;
use super::state::{FeedItem, Stage};

impl CodeExplainerView {
    pub(super) fn render_context_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let worktree_enabled = self.app_state.read(cx).settings.git_worktree_enabled;
        let repo_raw = self.repo_path_input.read(cx).value().trim().to_string();
        let repo_name = display_repo_name(&repo_raw);
        let branch_raw = self.branch_input.read(cx).value().trim().to_string();
        let branch_label = if branch_raw.is_empty() {
            "Working copy".to_string()
        } else {
            branch_raw
        };
        let request_raw = self.request_input.read(cx).value().trim().to_string();
        let request_summary = summarize_single_line(&request_raw, 140);
        let is_running = self.stage == Stage::Investigating && self.is_generating;
        let chevron = if self.context_expanded {
            LucideIcon::ChevronUp
        } else {
            LucideIcon::ChevronDown
        };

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
                    .py_2p5()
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
                                    .when(!repo_name.is_empty(), |row| {
                                        row.child(render_context_pill(
                                            LucideIcon::Folder,
                                            repo_name,
                                            false,
                                            cx,
                                        ))
                                    })
                                    .when(worktree_enabled, |row| {
                                        row.child(render_context_pill(
                                            LucideIcon::GitMerge,
                                            branch_label.clone(),
                                            true,
                                            cx,
                                        ))
                                    })
                                    .child(render_context_pill(
                                        LucideIcon::Cpu,
                                        self.selected_model.clone(),
                                        false,
                                        cx,
                                    )),
                            )
                            .when(!request_summary.is_empty(), |col| {
                                col.child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .truncate()
                                        .child(request_summary),
                                )
                            }),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .flex_shrink_0()
                            .child(
                                Button::new("explain-toggle-context")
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
                            .when(is_running, |row| {
                                row.child(
                                    Button::new("explain-cancel")
                                        .danger()
                                        .small()
                                        .icon(Icon::new(LucideIcon::Square).small())
                                        .label("Cancel")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.stop_and_reset(true, window, cx);
                                        })),
                                )
                            }),
                    ),
            )
            .when(self.context_expanded, |bar| {
                bar.child(
                    v_flex()
                        .gap_3()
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
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_1p5()
                                        .text_xs()
                                        .child(
                                            div()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.muted_foreground)
                                                .child("Project Directory:"),
                                        )
                                        .child(
                                            div()
                                                .font_family(theme.mono_font_family.clone())
                                                .text_color(theme.foreground)
                                                .child(repo_raw),
                                        ),
                                )
                                .when(worktree_enabled, |row| {
                                    row.child(
                                        h_flex()
                                            .items_center()
                                            .gap_1p5()
                                            .text_xs()
                                            .child(
                                                div()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme.muted_foreground)
                                                    .child("Branch:"),
                                            )
                                            .child(
                                                div()
                                                    .font_family(theme.mono_font_family.clone())
                                                    .text_color(theme.foreground)
                                                    .child(branch_label),
                                            ),
                                    )
                                }),
                        )
                        .child(
                            v_flex()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.muted_foreground)
                                        .child("What should be explained?"),
                                )
                                .child(
                                    div()
                                        .max_h(px(160.))
                                        .overflow_y_scrollbar()
                                        .p_3()
                                        .rounded(theme.radius)
                                        .border_1()
                                        .border_color(theme.border)
                                        .bg(theme.sidebar)
                                        .text_xs()
                                        .text_color(theme.foreground)
                                        .child(request_raw),
                                ),
                        ),
                )
            })
    }

    pub(super) fn render_right_pane(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let indigo = hsla(243.0 / 360.0, 0.75, 0.59, 1.0);
        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);

        let stage_pill: Option<(&'static str, gpui_kit::Hsla)> = match self.stage {
            Stage::Idle => None,
            Stage::Investigating if self.is_generating => Some(("Investigating...", theme.primary)),
            Stage::Investigating if self.is_waiting_for_user => Some(("Waiting for reply", indigo)),
            Stage::Investigating => Some(("Active session", theme.muted_foreground)),
            Stage::DocReady => Some(("Documentation ready", green)),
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
            Stage::Idle => div().into_any_element(),
            Stage::Investigating => self.render_investigating_stage(&theme, cx),
            Stage::DocReady => self.render_doc_stage(&theme, cx),
        };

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
                            .child(Icon::new(LucideIcon::BookOpen).small())
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Investigation"),
                            )
                            .when(
                                self.stage == Stage::Investigating && self.is_generating,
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
                            .when(self.stage == Stage::DocReady, |row| {
                                row.child(
                                    Button::new("explain-copy-doc")
                                        .small()
                                        .icon(
                                            Icon::new(if self.copy_feedback.is_copied() {
                                                LucideIcon::Check
                                            } else {
                                                LucideIcon::Copy
                                            })
                                            .small(),
                                        )
                                        .label(if self.copy_feedback.is_copied() {
                                            "Copied!"
                                        } else {
                                            "Copy"
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.copy_doc(cx);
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

    fn render_investigating_stage(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let can_reply = self.is_waiting_for_user && !self.is_generating;
        let reply_has_text = !self.reply_input.read(cx).value().trim().is_empty();

        let feed_elements: Vec<AnyElement> = self
            .feed
            .iter()
            .map(|item| match item {
                FeedItem::Chat { uid, sender, text } => match sender {
                    ChatSender::User => render_user_chat_bubble(text.clone(), None, theme),
                    ChatSender::Copilot => {
                        render_copilot_chat_bubble("explain-msg", *uid, text.clone(), theme)
                    }
                },
                FeedItem::Status(text) => render_status_feed_pill(text.clone(), theme),
            })
            .collect();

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
                            .id("explain-feed-scroll")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.feed_scroll_handle)
                            .p_6()
                            .gap_3()
                            .when(self.feed.is_empty() && self.is_generating, |col| {
                                col.child(render_feed_empty_spinner(
                                    "Initializing Copilot explainer session...",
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
            .child({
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
                            "explain-dismiss-notice",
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
                                self.current_suggestions.iter().enumerate().map(|(idx, sug)| {
                                    let value = sug.clone();
                                    Button::new(("explain-suggestion", idx))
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
                                Button::new("explain-proceed")
                                    .small()
                                    .disabled(!can_reply)
                                    .label("Proceed")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.submit_answer(
                                            "Proceed with what you know now and write the documentation."
                                                .to_string(),
                                            false,
                                            window,
                                            cx,
                                        );
                                    })),
                            )
                            .child(if self.is_generating {
                                Button::new("explain-cancel-turn")
                                    .danger()
                                    .icon(Icon::new(LucideIcon::Square).small())
                                    .label("Cancel")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.cancel_active_turn(window, cx);
                                    }))
                            } else {
                                Button::new("explain-send-answer")
                                    .primary()
                                    .disabled(!can_reply || !reply_has_text)
                                    .icon(Icon::new(LucideIcon::Send).small())
                                    .label("Send")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.submit_reply_input(window, cx);
                                    }))
                            }),
                    )
            })
            .into_any_element()
    }

    fn render_doc_stage(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);
        let red = hsla(0.0, 0.78, 0.55, 1.0);
        let refinement_non_empty = !self.refinement_input.read(cx).value().trim().is_empty();

        v_flex()
            .size_full()
            .child({
                let view_for_notice = cx.entity();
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
                                    "explain-doc-dismiss-notice",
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
                            .child(
                                div()
                                    .p_5()
                                    .rounded(theme.radius_lg)
                                    .border_1()
                                    .border_color(theme.border)
                                    .bg(theme.sidebar)
                                    .child(
                                        MarkdownView::new(
                                            ("explain-final-doc", self.doc_version),
                                            self.doc_markdown.clone(),
                                        )
                                        .selectable(true),
                                    ),
                            ),
                    )
            })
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
                                .child("What should be changed or expanded?"),
                        )
                        .child(Textarea::new(&self.refinement_input).h(px(88.)))
                        .child(
                            h_flex()
                                .justify_end()
                                .gap_2()
                                .child(
                                    Button::new("explain-cancel-refine")
                                        .ghost()
                                        .small()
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
                                    Button::new("explain-submit-refine")
                                        .primary()
                                        .small()
                                        .disabled(!refinement_non_empty)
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
                            .when_some(self.saved_path.clone(), |row, fb| {
                                let (color, icon, msg) = match fb {
                                    Ok(p) => {
                                        (green, LucideIcon::FileCheck, format!("Saved to {p}"))
                                    }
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
                                    Button::new("explain-refine")
                                        .small()
                                        .icon(Icon::new(LucideIcon::Pencil).small())
                                        .label("Refine")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.is_refining = true;
                                            cx.notify();
                                        })),
                                )
                            })
                            .child(
                                Button::new("explain-save-doc")
                                    .primary()
                                    .small()
                                    .disabled(self.is_refining)
                                    .icon(Icon::new(LucideIcon::Save).small())
                                    .label("Save as Markdown")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.save_doc(window, cx);
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }
}
