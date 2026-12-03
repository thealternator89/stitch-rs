use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Icon, Sizable as _, Theme, h_flex, v_flex};
use gpui_kit::{
    AnyElement, FontWeight, IntoElement, ParentElement as _, Styled as _, div, hsla,
    prelude::FluentBuilder as _, px,
};

use crate::ui::components::MarkdownView;

/// Identifies the author of a chat message in conversational tool feeds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatSender {
    Copilot,
    User,
}

/// Renders a monospace terminal status pill in a conversational feed.
pub fn render_status_feed_pill(text: String, theme: &Theme) -> AnyElement {
    h_flex()
        .w_full()
        .min_w_0()
        .justify_start()
        .child(
            h_flex()
                .items_center()
                .gap_2()
                .max_w(px(760.))
                .min_w_0()
                .px_3()
                .py_1p5()
                .rounded(theme.radius)
                .border_1()
                .border_color(theme.border)
                .bg(theme.sidebar)
                .font_family(theme.mono_font_family.clone())
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(Icon::new(LucideIcon::Terminal).xsmall())
                .child(div().flex_1().min_w_0().child(text)),
        )
        .into_any_element()
}

/// Renders a Copilot markdown response bubble in a conversational feed.
pub fn render_copilot_chat_bubble(
    id_prefix: &'static str,
    uid: usize,
    text: String,
    theme: &Theme,
) -> AnyElement {
    h_flex()
        .w_full()
        .min_w_0()
        .justify_start()
        .child(
            v_flex()
                .max_w(px(760.))
                .min_w_0()
                .overflow_hidden()
                .p_4()
                .gap_1p5()
                .rounded(theme.radius_lg)
                .border_1()
                .border_color(theme.border)
                .bg(theme.sidebar)
                .child(
                    h_flex()
                        .items_center()
                        .gap_1p5()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.muted_foreground)
                        .child(Icon::new(LucideIcon::Bot).xsmall())
                        .child("Copilot"),
                )
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .text_sm()
                        .text_color(theme.foreground)
                        .child(MarkdownView::new((id_prefix, uid), text).selectable(true)),
                ),
        )
        .into_any_element()
}

/// Renders a user message bubble in a conversational feed, with an optional attachment badge.
pub fn render_user_chat_bubble(
    text: String,
    attachment_label: Option<String>,
    theme: &Theme,
) -> AnyElement {
    let indigo = hsla(243.0 / 360.0, 0.75, 0.59, 1.0);

    h_flex()
        .w_full()
        .min_w_0()
        .justify_end()
        .child(
            v_flex()
                .max_w(px(560.))
                .min_w_0()
                .overflow_hidden()
                .p_3p5()
                .gap_1()
                .rounded(theme.radius_lg)
                .bg(indigo)
                .text_color(gpui_kit::white())
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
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
                        .when_some(attachment_label, |row, label| {
                            row.child(
                                h_flex()
                                    .items_center()
                                    .gap_1()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded(px(4.))
                                    .bg(gpui_kit::white().opacity(0.18))
                                    .text_xs()
                                    .text_color(gpui_kit::white())
                                    .child(Icon::new(LucideIcon::Paperclip).xsmall())
                                    .child(label),
                            )
                        }),
                )
                .child(div().w_full().min_w_0().text_sm().child(text)),
        )
        .into_any_element()
}

/// Renders the centered loading spinner shown when a conversational feed has no items yet.
pub fn render_feed_empty_spinner(message: impl Into<String>, theme: &Theme) -> impl IntoElement {
    v_flex()
        .py_12()
        .items_center()
        .justify_center()
        .gap_3()
        .child(Spinner::new().large().color(theme.primary))
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.muted_foreground)
                .child(message.into()),
        )
}

/// Renders the inline small spinner shown at the bottom of a feed while Copilot is working.
pub fn render_feed_working_indicator(
    message: impl Into<String>,
    theme: &Theme,
) -> impl IntoElement {
    h_flex()
        .items_center()
        .gap_2()
        .pt_1()
        .text_xs()
        .text_color(theme.muted_foreground)
        .child(Spinner::new().small().color(theme.primary))
        .child(message.into())
}

/// Renders the "Suggested answers (click to reply):" section above the chat composer.
pub fn render_suggestion_chips<E: IntoElement>(
    chips: impl IntoIterator<Item = E>,
    theme: &Theme,
) -> impl IntoElement {
    v_flex()
        .gap_1p5()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.muted_foreground)
                .child("Suggested answers (click to reply):"),
        )
        .child(h_flex().flex_wrap().gap_2().children(chips))
}
