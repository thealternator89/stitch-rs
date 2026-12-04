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
    display_repo_name, render_chat_input, render_context_pill, render_notice_banner,
};

use super::DiagramBuilderView;
use super::state::FeedItem;

impl DiagramBuilderView {
    pub(super) fn render_chat_panel(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let indigo = hsla(243.0 / 360.0, 0.75, 0.59, 1.0);
        let red = hsla(0.0, 0.78, 0.55, 1.0);
        let mono_font = theme.mono_font_family.clone();
        let has_change_text = !self.change_input.read(cx).value().trim().is_empty();
        let repo_name = self
            .active_project_dir
            .as_ref()
            .map(|p| display_repo_name(&p.to_string_lossy()))
            .unwrap_or_default();

        let feed_elements: Vec<AnyElement> = self
            .feed
            .iter()
            .map(|item| match item {
                FeedItem::UserPrompt(text) => h_flex()
                    .w_full()
                    .min_w_0()
                    .justify_end()
                    .child(
                        v_flex()
                            .max_w_full()
                            .min_w_0()
                            .overflow_hidden()
                            .p_3()
                            .gap_1()
                            .rounded(theme.radius_lg)
                            .bg(indigo)
                            .text_color(gpui_kit::white())
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_1p5()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(gpui_kit::white().opacity(0.85))
                                    .child(Icon::new(LucideIcon::User).xsmall())
                                    .child("You"),
                            )
                            .child(div().w_full().min_w_0().text_sm().child(text.clone())),
                    )
                    .into_any_element(),
                FeedItem::Status { text, is_error } => {
                    let color = if *is_error {
                        red
                    } else {
                        theme.muted_foreground
                    };
                    let icon = if *is_error {
                        LucideIcon::CircleAlert
                    } else {
                        LucideIcon::Terminal
                    };
                    h_flex()
                        .w_full()
                        .min_w_0()
                        .justify_start()
                        .child(
                            h_flex()
                                .items_start()
                                .gap_2()
                                .w_full()
                                .min_w_0()
                                .px_2p5()
                                .py_1p5()
                                .rounded(theme.radius)
                                .border_1()
                                .border_color(if *is_error {
                                    red.opacity(0.35)
                                } else {
                                    theme.border
                                })
                                .bg(if *is_error {
                                    red.opacity(0.08)
                                } else {
                                    theme.sidebar
                                })
                                .font_family(mono_font.clone())
                                .text_xs()
                                .text_color(color)
                                .child(Icon::new(icon).xsmall().flex_shrink_0())
                                .child(div().flex_1().min_w_0().child(text.clone())),
                        )
                        .into_any_element()
                }
            })
            .collect();

        v_flex()
            .size_full()
            .min_w_0()
            .bg(theme.background)
            .child(
                v_flex()
                    .gap_2()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(theme.border)
                    .bg(theme.sidebar)
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(Icon::new(LucideIcon::MessageSquareText).small())
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("Changes"),
                                    ),
                            )
                            .child(render_context_pill(
                                LucideIcon::Cpu,
                                self.selected_model.clone(),
                                false,
                                cx,
                            )),
                    )
                    .when(!repo_name.is_empty(), |hdr| {
                        hdr.child(render_context_pill(
                            LucideIcon::Folder,
                            repo_name,
                            false,
                            cx,
                        ))
                    }),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .child(
                        v_flex()
                            .id("diagram-feed-scroll")
                            .size_full()
                            .min_w_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.feed_scroll_handle)
                            .p_4()
                            .gap_2p5()
                            .children(feed_elements)
                            .when(self.is_generating, |col| {
                                col.child(
                                    h_flex()
                                        .items_center()
                                        .gap_2()
                                        .pt_1()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(Spinner::new().small().color(theme.primary))
                                        .child("Working..."),
                                )
                            }),
                    )
                    .vertical_scrollbar(&self.feed_scroll_handle),
            )
            .child({
                let view_for_notice = cx.entity();
                v_flex()
                    .gap_2()
                    .px_4()
                    .py_3()
                    .border_t_1()
                    .border_color(theme.border)
                    .bg(theme.sidebar)
                    .when_some(self.status_notice.clone(), |footer, note| {
                        footer.child(render_notice_banner(
                            "diagram-dismiss-notice",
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
                        h_flex()
                            .items_end()
                            .gap_2()
                            .child(render_chat_input(&self.change_input, self.is_generating))
                            .child(if self.is_generating {
                                Button::new("diagram-cancel-turn")
                                    .danger()
                                    .small()
                                    .icon(Icon::new(LucideIcon::Square).small())
                                    .label("Cancel")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.cancel_active_turn(window, cx);
                                    }))
                            } else {
                                Button::new("diagram-send-change")
                                    .primary()
                                    .small()
                                    .disabled(!has_change_text)
                                    .icon(Icon::new(LucideIcon::Send).small())
                                    .label("Send")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.submit_change_input(window, cx);
                                    }))
                            }),
                    )
            })
            .into_any_element()
    }
}
