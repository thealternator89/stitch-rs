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

use crate::features::settings::SettingsTab;
use crate::ui::components::{render_fetched_ticket_card, render_inline_error_box};

use super::TestCaseWriterView;

impl TestCaseWriterView {
    pub(super) fn render_start_screen(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let settings = &self.app_state.read(cx).settings;
        let issues_configured = match settings.sources.issues.as_str() {
            "azureDevOps" => settings.connectors.is_azure_configured(),
            "github" => settings.connectors.is_github_configured(),
            _ => false,
        };
        let issue_source_label = match settings.sources.issues.as_str() {
            "azureDevOps" => "Azure DevOps",
            "github" => "GitHub",
            _ => "Unconfigured",
        };
        let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);
        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);

        let app_state_for_warn = self.app_state.clone();
        let direct_ticket_id = self.selected_ticket_id.clone();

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
                    .when(!issues_configured, |col| {
                        col.child(
                            v_flex()
                                .p_3()
                                .gap_2()
                                .rounded(theme.radius)
                                .border_1()
                                .border_color(amber.opacity(0.45))
                                .bg(amber.opacity(0.08))
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_1p5()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(amber)
                                        .child(Icon::new(LucideIcon::TriangleAlert).small())
                                        .child("Connector Setup Required"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.foreground)
                                        .child("Configure Azure DevOps or GitHub and select Issues Tracker Source to search and update tickets."),
                                )
                                .child(
                                    Button::new("tc-open-connectors")
                                        .small()
                                        .icon(Icon::new(LucideIcon::Plug).small())
                                        .label("Open Connectors Settings")
                                        .on_click(move |_, _, cx| {
                                            app_state_for_warn.update(cx, |state, cx| {
                                                state.navigate_to_settings_tab(
                                                    SettingsTab::Connectors,
                                                    cx,
                                                );
                                                cx.notify();
                                            });
                                        }),
                                ),
                        )
                    })
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(
                                h_flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.foreground)
                                            .child(format!("Ticket Search ({issue_source_label})")),
                                    )
                                    .when_some(direct_ticket_id, |row, ticket_id| {
                                        row.child(
                                            Button::new("tc-fetch-ticket-preview")
                                                .ghost()
                                                .xsmall()
                                                .disabled(self.fetching_ticket || self.is_generating)
                                                .loading(self.fetching_ticket)
                                                .label("Fetch")
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    this.fetch_ticket_by_id(
                                                        &ticket_id, window, cx,
                                                    );
                                                })),
                                        )
                                    }),
                            )
                            .child(self.ticket_search.clone()),
                    )
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.foreground)
                                    .child("Additional Context (Optional)"),
                            )
                            .child(
                                Textarea::new(&self.additional_context_input)
                                    .h(px(110.))
                                    .disabled(self.is_generating),
                            ),
                    )
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.foreground)
                                    .child("Copilot Model"),
                            )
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
                        Button::new("generate-test-cases")
                            .primary()
                            .w_full()
                            .disabled(self.selected_ticket_id.is_none())
                            .icon(Icon::new(LucideIcon::Sparkles).small())
                            .label("Generate Test Cases")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.handle_generate_test_cases(window, cx);
                            })),
                    )
                    .when_some(self.fetched_ticket.clone(), |col, ticket| {
                        col.child(render_fetched_ticket_card(ticket, &theme))
                    }),
            )
            .into_any_element()
    }
}
