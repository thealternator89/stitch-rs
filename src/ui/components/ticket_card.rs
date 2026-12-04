use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _, Theme, h_flex, v_flex};
use gpui_kit::{
    FontWeight, IntoElement, ParentElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};

use crate::infrastructure::providers::confluence::strip_html_for_preview;
use crate::types::{AppSettings, TicketData};
use crate::ui::components::DirectIdMode;

/// Resolves the direct-ID input mode for issue trackers based on configured `sources.issues`.
pub fn ticket_id_mode_for(settings: &AppSettings) -> DirectIdMode {
    if settings.sources.issues.trim() == "github" {
        DirectIdMode::NumericOrRepoIssue
    } else {
        DirectIdMode::NumericOnly
    }
}

/// Renders a preview card for a fetched issue tracker ticket (description + optional AC).
pub fn render_fetched_ticket_card(ticket: TicketData, theme: &Theme) -> impl IntoElement {
    let id_label = ticket.id.unwrap_or_default();
    let preview = strip_html_for_preview(&ticket.description);
    let ac_preview = ticket
        .acceptance_criteria
        .as_deref()
        .map(strip_html_for_preview)
        .filter(|s| !s.is_empty());

    v_flex()
        .p_3p5()
        .gap_2()
        .rounded(theme.radius_lg)
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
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
                        .text_color(theme.muted_foreground)
                        .child(Icon::new(LucideIcon::Ticket).xsmall())
                        .child("FETCHED TICKET"),
                )
                .when(!id_label.is_empty(), |row| {
                    row.child(
                        div()
                            .px_1p5()
                            .py_0p5()
                            .rounded(theme.radius)
                            .bg(theme.secondary)
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .child(format!("#{id_label}")),
                    )
                }),
        )
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.foreground)
                .child(ticket.title),
        )
        .child(
            div()
                .max_h(px(140.))
                .overflow_y_scrollbar()
                .p_2p5()
                .rounded(theme.radius)
                .bg(theme.sidebar)
                .border_1()
                .border_color(theme.border)
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(if preview.is_empty() {
                    "(Ticket description is empty)".to_string()
                } else {
                    preview
                }),
        )
        .when_some(ac_preview, |card, ac| {
            card.child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.muted_foreground)
                            .child("Acceptance Criteria"),
                    )
                    .child(
                        div()
                            .max_h(px(90.))
                            .overflow_y_scrollbar()
                            .p_2()
                            .rounded(theme.radius)
                            .bg(theme.sidebar)
                            .border_1()
                            .border_color(theme.border)
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(ac),
                    ),
            )
        })
}
