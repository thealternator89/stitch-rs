use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Textarea;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex,
};
use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div, hsla,
    prelude::FluentBuilder as _, px,
};

use crate::ui::components::render_inline_error_box;

use super::IncidentReportAssistantView;

impl IncidentReportAssistantView {
    pub(super) fn render_start_screen(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);
        let can_start = !self.dump_input.read(cx).value().trim().is_empty();

        let label = |text: &'static str| {
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.foreground)
                .child(text)
        };
        let hint = |text: &'static str| {
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(text)
        };

        div()
            .size_full()
            .overflow_y_scrollbar()
            .p_8()
            .child(
                v_flex()
                    .w_full()
                    .max_w(px(680.))
                    .mx_auto()
                    .p_6()
                    .gap_5()
                    .rounded(theme.radius_lg)
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.sidebar)
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(label("What do you know so far?"))
                            .child(Textarea::new(&self.dump_input).h(px(220.)))
                            .child(hint(
                                "Share an unstructured dump of everything you know — alerts, timeline notes, Slack threads, user impact, mitigation steps, or suspected cause. Copilot will interview you one question at a time to fill in any gaps.",
                            )),
                    )
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(label("Copilot Model"))
                            .child(self.model_dropdown.clone()),
                    )
                    .when_some(self.validation_error.clone(), |col, err| {
                        col.child(render_inline_error_box(err, cx))
                    })
                    .when_some(self.status_notice.clone(), |col, note| {
                        col.child(
                            h_flex()
                                .p_3()
                                .gap_2()
                                .items_start()
                                .rounded(theme.radius)
                                .border_1()
                                .border_color(green.opacity(0.4))
                                .bg(green.opacity(0.08))
                                .text_xs()
                                .text_color(green)
                                .child(Icon::new(LucideIcon::Info).small())
                                .child(div().flex_1().child(note)),
                        )
                    })
                    .child(
                        Button::new("incident-start")
                            .primary()
                            .w_full()
                            .disabled(!can_start)
                            .icon(Icon::new(LucideIcon::Sparkles).small())
                            .label("Start Interview")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.handle_start(window, cx);
                            })),
                    ),
            )
            .into_any_element()
    }
}
