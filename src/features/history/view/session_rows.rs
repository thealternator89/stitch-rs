use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, hsla, prelude::FluentBuilder as _, px,
    relative,
};

use crate::infrastructure::database::DbSession;
use crate::ui::components::{cache_percentage, format_multiplier, format_token_count};

use super::UsageHistoryView;
use super::metrics::{compute_visualizer_fractions, format_timestamp_ms, icon_for_tool};

impl UsageHistoryView {
    pub(super) fn render_session_row(
        &self,
        session: &DbSession,
        max_session_tokens: u64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);
        let green_bg = hsla(152.0 / 360.0, 0.76, 0.40, 0.14);
        let cyan = hsla(192.0 / 360.0, 0.85, 0.45, 1.0);
        let mono_font = theme.mono_font_family.clone();

        let session_id = session.id;
        let is_expanded = self.expanded_sessions.contains(&session_id);
        let chevron = if is_expanded {
            LucideIcon::ChevronDown
        } else {
            LucideIcon::ChevronRight
        };
        let tool_icon = icon_for_tool(&session.tool_name);

        let in_tokens = session.total_input_tokens();
        let out_tokens = session.total_output_tokens();
        let cached_tokens = session.total_cache_read_tokens();
        let total_tokens = session.total_tokens();
        let cache_pct = cache_percentage(cached_tokens, in_tokens);

        let (bar_width, in_frac, out_frac) =
            compute_visualizer_fractions(in_tokens, out_tokens, max_session_tokens);

        let ctx_ref = session
            .context_reference
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("-")
            .to_string();
        let produced = session
            .ai_output
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("-")
            .to_string();
        let pushed = session
            .pushed
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string);
        let formatted_time = format_timestamp_ms(session.timestamp);

        v_flex()
            .w_full()
            .border_b_1()
            .border_color(theme.border)
            // Main clickable accordion header row
            .child(
                h_flex()
                    .id(("history-session-row", session_id as usize))
                    .w_full()
                    .px_4()
                    .py_3()
                    .items_center()
                    .gap_3()
                    .cursor_pointer()
                    .hover(|s| s.bg(theme.secondary_hover))
                    .when(is_expanded, |s| s.bg(theme.sidebar))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_session_expanded(session_id, cx);
                    }))
                    // Expand chevron + Tool Icon & Name
                    .child(
                        h_flex()
                            .w(px(195.))
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .child(
                                Icon::new(chevron)
                                    .xsmall()
                                    .text_color(theme.muted_foreground),
                            )
                            .child(
                                Icon::new(tool_icon)
                                    .small()
                                    .text_color(theme.primary),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.foreground)
                                    .truncate()
                                    .child(session.tool_name.clone()),
                            ),
                    )
                    // Context Reference badge
                    .child(
                        div()
                            .w(px(140.))
                            .min_w_0()
                            .child(if ctx_ref == "-" {
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("-")
                                    .into_any_element()
                            } else {
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded(px(4.))
                                    .bg(theme.secondary)
                                    .text_xs()
                                    .font_family(mono_font.clone())
                                    .text_color(theme.foreground)
                                    .truncate()
                                    .child(ctx_ref)
                                    .into_any_element()
                            }),
                    )
                    // Timestamp
                    .child(
                        div()
                            .w(px(130.))
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(formatted_time),
                    )
                    // Context Size Relative Visualizer bar (Green input + Cyan output)
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(180.))
                            .gap_1()
                            .pr_2()
                            .child(
                                h_flex()
                                    .w_full()
                                    .items_center()
                                    .justify_between()
                                    .text_xs()
                                    .child(
                                        div()
                                            .font_family(mono_font.clone())
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.foreground)
                                            .child(format!(
                                                "{} tokens",
                                                format_token_count(total_tokens)
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_color(theme.muted_foreground)
                                            .child(format!("{cache_pct}% cached")),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .h(px(7.))
                                    .rounded_full()
                                    .bg(theme.secondary)
                                    .overflow_hidden()
                                    .when(bar_width > 0.0, |track| {
                                        track.child(
                                            h_flex()
                                                .w(relative(bar_width))
                                                .h_full()
                                                .rounded_full()
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .w(relative(in_frac))
                                                        .h_full()
                                                        .bg(green),
                                                )
                                                .child(
                                                    div()
                                                        .w(relative(out_frac))
                                                        .h_full()
                                                        .bg(cyan),
                                                ),
                                        )
                                    }),
                            ),
                    )
                    // Produced column (`ai_output`)
                    .child(
                        div()
                            .w(px(135.))
                            .text_xs()
                            .text_color(theme.foreground)
                            .truncate()
                            .child(produced),
                    )
                    // Accepted column (`pushed` with green check icon or `-`)
                    .child(
                        div().w(px(135.)).child(match pushed {
                            Some(pushed_text) => h_flex()
                                .items_center()
                                .gap_1()
                                .px_2()
                                .py_0p5()
                                .rounded(px(4.))
                                .bg(green_bg)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(green)
                                .child(
                                    Icon::new(LucideIcon::CircleCheck)
                                        .xsmall()
                                        .text_color(green),
                                )
                                .child(div().truncate().child(pushed_text))
                                .into_any_element(),
                            None => div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("-")
                                .into_any_element(),
                        }),
                    ),
            )
            // Expanded LLM Usage Breakdown Table
            .when(is_expanded, |container| {
                container.child(self.render_expanded_llm_table(session, cx))
            })
            .into_any_element()
    }

    fn render_expanded_llm_table(&self, session: &DbSession, cx: &App) -> impl IntoElement {
        let theme = cx.theme();
        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);
        let green_bg = hsla(152.0 / 360.0, 0.76, 0.40, 0.14);
        let mono_font = theme.mono_font_family.clone();

        let usages = &session.llm_usages;
        let show_total = usages.len() > 1;
        let total_in = session.total_input_tokens();
        let total_out = session.total_output_tokens();
        let total_cached = session.total_cache_read_tokens();
        let total_cache_pct = cache_percentage(total_cached, total_in);

        div()
            .w_full()
            .px_8()
            .py_3()
            .bg(theme.sidebar)
            .border_t_1()
            .border_color(theme.border)
            .child(if usages.is_empty() {
                div()
                    .py_2()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child("No granular LLM usage rows recorded for this session.")
                    .into_any_element()
            } else {
                v_flex()
                    .w_full()
                    .rounded(theme.radius)
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .overflow_hidden()
                    // Table Header
                    .child(
                        h_flex()
                            .w_full()
                            .px_3()
                            .py_2()
                            .bg(theme.sidebar)
                            .border_b_1()
                            .border_color(theme.border)
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.muted_foreground)
                            .child(div().flex_1().min_w_0().child("Phase / Label"))
                            .child(div().w(px(160.)).child("Model"))
                            .child(
                                div()
                                    .w(px(72.))
                                    .flex()
                                    .justify_end()
                                    .child("Multiplier"),
                            )
                            .child(
                                div()
                                    .w(px(105.))
                                    .flex()
                                    .justify_end()
                                    .child("Input Tokens"),
                            )
                            .child(
                                div()
                                    .w(px(105.))
                                    .flex()
                                    .justify_end()
                                    .child("Output Tokens"),
                            )
                            .child(
                                div()
                                    .w(px(105.))
                                    .flex()
                                    .justify_end()
                                    .child("Cached Tokens"),
                            )
                            .child(
                                div()
                                    .w(px(80.))
                                    .flex()
                                    .justify_end()
                                    .child("% Cached"),
                            ),
                    )
                    // Table Rows
                    .children(usages.iter().enumerate().map(|(idx, row)| {
                        let row_pct = cache_percentage(row.cache_read_tokens, row.input_tokens);
                        let row_mono = mono_font.clone();
                        h_flex()
                            .w_full()
                            .px_3()
                            .py_2()
                            .items_center()
                            .when(idx > 0, |el| el.border_t_1().border_color(theme.border))
                            .text_xs()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .pr_2()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.foreground)
                                    .child(row.label.clone()),
                            )
                            .child(
                                div()
                                    .w(px(160.))
                                    .pr_2()
                                    .truncate()
                                    .font_family(row_mono.clone())
                                    .text_color(theme.muted_foreground)
                                    .child(row.model.clone()),
                            )
                            .child(
                                div()
                                    .w(px(72.))
                                    .flex()
                                    .justify_end()
                                    .font_family(row_mono.clone())
                                    .text_color(theme.muted_foreground)
                                    .child(format_multiplier(row.multiplier)),
                            )
                            .child(
                                div()
                                    .w(px(105.))
                                    .flex()
                                    .justify_end()
                                    .font_family(row_mono.clone())
                                    .text_color(theme.foreground)
                                    .child(format_token_count(row.input_tokens)),
                            )
                            .child(
                                div()
                                    .w(px(105.))
                                    .flex()
                                    .justify_end()
                                    .font_family(row_mono.clone())
                                    .text_color(theme.foreground)
                                    .child(format_token_count(row.output_tokens)),
                            )
                            .child(
                                div()
                                    .w(px(105.))
                                    .flex()
                                    .justify_end()
                                    .font_family(row_mono)
                                    .text_color(theme.muted_foreground)
                                    .child(format_token_count(row.cache_read_tokens)),
                            )
                            .child(
                                div()
                                    .w(px(80.))
                                    .flex()
                                    .justify_end()
                                    .child(
                                        div()
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded(px(4.))
                                            .bg(green_bg)
                                            .text_color(green)
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(format!("{row_pct}%")),
                                    ),
                            )
                    }))
                    // Bold Total Summary Footer Row when llm_usages.len() > 1
                    .when(show_total, |table| {
                        let total_mono = mono_font.clone();
                        table.child(
                            h_flex()
                                .w_full()
                                .px_3()
                                .py_2()
                                .items_center()
                                .bg(theme.sidebar)
                                .border_t_1()
                                .border_color(theme.border)
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_color(theme.foreground)
                                        .child("Total"),
                                )
                                .child(div().w(px(160.)).child(""))
                                .child(div().w(px(72.)).child(""))
                                .child(
                                    div()
                                        .w(px(105.))
                                        .flex()
                                        .justify_end()
                                        .font_family(total_mono.clone())
                                        .text_color(theme.foreground)
                                        .child(format_token_count(total_in)),
                                )
                                .child(
                                    div()
                                        .w(px(105.))
                                        .flex()
                                        .justify_end()
                                        .font_family(total_mono.clone())
                                        .text_color(theme.foreground)
                                        .child(format_token_count(total_out)),
                                )
                                .child(
                                    div()
                                        .w(px(105.))
                                        .flex()
                                        .justify_end()
                                        .font_family(total_mono)
                                        .text_color(theme.foreground)
                                        .child(format_token_count(total_cached)),
                                )
                                .child(
                                    div()
                                        .w(px(80.))
                                        .flex()
                                        .justify_end()
                                        .text_color(green)
                                        .child(format!("{total_cache_pct}%")),
                                ),
                        )
                    })
                    .into_any_element()
            })
    }
}
