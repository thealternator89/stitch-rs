use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, Size, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, FontWeight, IntoElement, ParentElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px,
};

use crate::app_state::ActiveView;

/// Renders the standard top tool header bar with icon, label, subtitle, and optional right actions.
pub fn render_tool_header(
    view: ActiveView,
    right_actions: Option<AnyElement>,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();

    h_flex()
        .items_center()
        .justify_between()
        .px_6()
        .py_4()
        .border_b_1()
        .border_color(theme.border)
        .child(
            h_flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(36.))
                        .rounded(theme.radius_lg)
                        .bg(theme.secondary)
                        .text_color(theme.accent_foreground)
                        .child(Icon::new(view.icon()).with_size(Size::Medium)),
                )
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(view.label()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(view.subtitle()),
                        ),
                ),
        )
        .when_some(right_actions, |header, actions| header.child(actions))
}
