use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::select::Select;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IndexPath, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    App, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div, hsla,
    prelude::FluentBuilder as _, px,
};

use crate::ui::components::format_token_count;

use super::UsageHistoryView;
use super::metrics::{ALL_TOOLS_VALUE, HistoryKpiSummary};

impl UsageHistoryView {
    pub(super) fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let has_sessions = !self.sessions.is_empty();
        let confirming = self.confirming_clear;

        h_flex()
            .w_full()
            .px_6()
            .py_4()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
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
                            .rounded(theme.radius)
                            .bg(theme.secondary)
                            .text_color(theme.foreground)
                            .child(Icon::new(LucideIcon::ChartBar)),
                    )
                    .child(
                        v_flex()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.foreground)
                                    .child("Usage History & Telemetry"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(
                                        "30-day local SQLite token audit log, cache hit savings, and per-phase LLM breakdown.",
                                    ),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("refresh-history-btn")
                            .outline()
                            .small()
                            .icon(Icon::new(LucideIcon::RefreshCw).xsmall())
                            .label("Refresh")
                            .disabled(self.is_loading)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.reload_history(window, cx);
                            })),
                    )
                    .child({
                        let btn = Button::new("clear-all-history-btn")
                            .small()
                            .icon(Icon::new(LucideIcon::Trash).xsmall())
                            .disabled(!has_sessions)
                            .label(if confirming {
                                "Click again to confirm!"
                            } else {
                                "Clear All History"
                            });
                        let btn = if confirming {
                            btn.danger()
                        } else {
                            btn.outline()
                        };
                        btn.on_click(cx.listener(|this, _, window, cx| {
                            this.handle_clear_click(window, cx);
                        }))
                    }),
            )
    }

    pub(super) fn render_kpi_cards(&self, kpi: &HistoryKpiSummary, cx: &App) -> impl IntoElement {
        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);
        let cyan = hsla(192.0 / 360.0, 0.85, 0.45, 1.0);

        h_flex()
            .w_full()
            .gap_3()
            .child(render_kpi_card(
                "Total Runs",
                format_token_count(kpi.total_runs as u64),
                "Recorded tool sessions (last 30 days)",
                LucideIcon::Layers,
                None,
                cx,
            ))
            .child(render_kpi_card(
                "Input Tokens",
                format_token_count(kpi.total_input_tokens),
                "Prompt & codebase context tokens",
                LucideIcon::ArrowUpRight,
                Some(green),
                cx,
            ))
            .child(render_kpi_card(
                "Output Tokens",
                format_token_count(kpi.total_output_tokens),
                "Generated response & JSONL tokens",
                LucideIcon::Sparkles,
                Some(cyan),
                cx,
            ))
            .child(render_kpi_card(
                "Cache Savings",
                format!("{}%", kpi.cache_savings_pct),
                &format!(
                    "{} cached prompt tokens",
                    format_token_count(kpi.total_cached_tokens)
                ),
                LucideIcon::Zap,
                Some(green),
                cx,
            ))
    }

    pub(super) fn render_filter_bar(
        &self,
        filtered_count: usize,
        total_count: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let has_active_filter =
            !self.search_query.trim().is_empty() || self.selected_tool != ALL_TOOLS_VALUE;

        h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                h_flex()
                    .flex_1()
                    .items_center()
                    .gap_2()
                    .child(
                        div().w(px(360.)).child(
                            Input::new(&self.search_input)
                                .small()
                                .prefix(
                                    Icon::new(LucideIcon::Search)
                                        .xsmall()
                                        .text_color(theme.muted_foreground),
                                )
                                .cleanable(true),
                        ),
                    )
                    .child(
                        div()
                            .w(px(210.))
                            .child(Select::new(&self.tool_select).small()),
                    )
                    .when(has_active_filter, |row| {
                        row.child(
                            Button::new("reset-history-filters-btn")
                                .ghost()
                                .small()
                                .icon(Icon::new(LucideIcon::X).xsmall())
                                .label("Reset Filters")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.search_query.clear();
                                    this.selected_tool = ALL_TOOLS_VALUE.to_string();
                                    this.search_input.update(cx, |input, cx| {
                                        input.set_value(String::new(), window, cx);
                                    });
                                    this.tool_select.update(cx, |select, cx| {
                                        select.set_selected_index(
                                            Some(IndexPath::new(0)),
                                            window,
                                            cx,
                                        );
                                    });
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(if filtered_count == total_count {
                        format!("{total_count} session(s)")
                    } else {
                        format!("Showing {filtered_count} of {total_count} session(s)")
                    }),
            )
    }
}

fn render_kpi_card(
    title: &'static str,
    value: String,
    subtitle: &str,
    icon: LucideIcon,
    accent: Option<gpui_kit::Hsla>,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let accent_color = accent.unwrap_or(theme.primary);

    v_flex()
        .flex_1()
        .p_4()
        .gap_1p5()
        .rounded(theme.radius)
        .border_1()
        .border_color(theme.border)
        .bg(theme.sidebar)
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.muted_foreground)
                        .child(title),
                )
                .child(Icon::new(icon).small().text_color(accent_color)),
        )
        .child(
            div()
                .text_xl()
                .font_weight(FontWeight::BOLD)
                .text_color(accent.unwrap_or(theme.foreground))
                .child(value),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .truncate()
                .child(subtitle.to_string()),
        )
}
