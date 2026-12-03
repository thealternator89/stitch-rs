mod metrics;
mod panels;
mod session_rows;

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::{SelectEvent, SelectState};
use gpui_kit::component::{ActiveTheme as _, Icon, IndexPath, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, Subscription, Window, div, hsla,
    prelude::FluentBuilder as _, px,
};

use crate::infrastructure::database::{DbSession, UsageDatabase};
use crate::infrastructure::runtime::spawn_tokio;

use metrics::{
    ALL_TOOLS_VALUE, ToolFilterOption, build_tool_select_items, compute_kpi_summary,
    filter_history_sessions,
};

pub struct UsageHistoryView {
    usage_db: Arc<UsageDatabase>,
    sessions: Vec<DbSession>,
    is_loading: bool,
    error_message: Option<String>,
    search_input: Entity<InputState>,
    search_query: String,
    tool_select: Entity<SelectState<Vec<ToolFilterOption>>>,
    selected_tool: String,
    expanded_sessions: HashSet<i64>,
    confirming_clear: bool,
    clear_confirm_gen: u64,
    _subscriptions: Vec<Subscription>,
}

impl UsageHistoryView {
    pub fn new(
        usage_db: Arc<UsageDatabase>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Search by ticket, PR, Confluence ID, output, or pushed status...")
        });

        let initial_items = build_tool_select_items(&[]);
        let tool_select = cx.new(|cx| {
            SelectState::new(initial_items, Some(IndexPath::new(0)), window, cx)
        });

        let search_sub = cx.subscribe(&search_input, |this, input, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.search_query = input.read(cx).value().to_string();
                cx.notify();
            }
        });

        let select_sub = cx.subscribe(
            &tool_select,
            |this, _, event: &SelectEvent<Vec<ToolFilterOption>>, cx| {
                let SelectEvent::Confirm(maybe_val) = event;
                let chosen = maybe_val
                    .clone()
                    .unwrap_or_else(|| ALL_TOOLS_VALUE.to_string());
                this.selected_tool = chosen;
                cx.notify();
            },
        );

        let mut this = Self {
            usage_db,
            sessions: Vec::new(),
            is_loading: false,
            error_message: None,
            search_input,
            search_query: String::new(),
            tool_select,
            selected_tool: ALL_TOOLS_VALUE.to_string(),
            expanded_sessions: HashSet::new(),
            confirming_clear: false,
            clear_confirm_gen: 0,
            _subscriptions: vec![search_sub, select_sub],
        };

        this.reload_history(window, cx);
        this
    }

    /// Reloads session history from SQLite asynchronously.
    pub fn reload_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let db = Arc::clone(&self.usage_db);
        self.is_loading = true;
        self.error_message = None;
        cx.notify();

        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let res = spawn_tokio(async move { db.get_history() }).await;
                let _ = cx.update(|window, cx| {
                    view.update(cx, |this, cx| {
                        this.is_loading = false;
                        match res {
                            Ok(Ok(rows)) => {
                                this.apply_loaded_sessions(rows, Some(window), cx);
                            }
                            Ok(Err(err)) => {
                                this.error_message = Some(err.to_string());
                            }
                            Err(err) => {
                                this.error_message = Some(err.to_string());
                            }
                        }
                        cx.notify();
                    });
                });
            })
            .detach();
    }

    /// Reloads session history synchronously (called when a tool logs a session or records a push).
    pub fn refresh_from_db(&mut self, cx: &mut Context<Self>) {
        match self.usage_db.get_history() {
            Ok(rows) => {
                self.sessions = rows;
                self.error_message = None;
            }
            Err(err) => {
                self.error_message = Some(err.to_string());
            }
        }
        cx.notify();
    }

    fn apply_loaded_sessions(
        &mut self,
        rows: Vec<DbSession>,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        self.sessions = rows;
        self.error_message = None;
        if let Some(window) = window {
            let items = build_tool_select_items(&self.sessions);
            let current = self.selected_tool.clone();
            self.tool_select.update(cx, |select, cx| {
                select.set_items(items, window, cx);
                select.set_selected_value(&current, window, cx);
            });
        }
    }

    fn handle_clear_click(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.confirming_clear {
            self.confirming_clear = true;
            self.clear_confirm_gen = self.clear_confirm_gen.wrapping_add(1);
            let confirm_gen = self.clear_confirm_gen;
            cx.notify();

            let view = cx.entity();
            cx.spawn(async move |_, cx| {
                cx.background_executor().timer(Duration::from_secs(3)).await;
                view.update(cx, |this, cx| {
                    if this.confirming_clear && this.clear_confirm_gen == confirm_gen {
                        this.confirming_clear = false;
                        cx.notify();
                    }
                });
            })
            .detach();
            return;
        }

        // Second click confirmed!
        self.confirming_clear = false;
        self.clear_confirm_gen = self.clear_confirm_gen.wrapping_add(1);
        let db = Arc::clone(&self.usage_db);
        let view = cx.entity();

        window
            .spawn(cx, async move |cx| {
                let res = spawn_tokio(async move { db.clear_history() }).await;
                let _ = cx.update(|window, cx| {
                    view.update(cx, |this, cx| {
                        match res {
                            Ok(Ok(())) => {
                                this.sessions.clear();
                                this.expanded_sessions.clear();
                                this.selected_tool = ALL_TOOLS_VALUE.to_string();
                                let items = build_tool_select_items(&[]);
                                this.tool_select.update(cx, |select, cx| {
                                    select.set_items(items, window, cx);
                                    select.set_selected_index(Some(IndexPath::new(0)), window, cx);
                                });
                            }
                            Ok(Err(err)) => {
                                this.error_message = Some(err.to_string());
                            }
                            Err(err) => {
                                this.error_message = Some(err.to_string());
                            }
                        }
                        cx.notify();
                    });
                });
            })
            .detach();
    }

    fn toggle_session_expanded(&mut self, session_id: i64, cx: &mut Context<Self>) {
        if !self.expanded_sessions.remove(&session_id) {
            self.expanded_sessions.insert(session_id);
        }
        cx.notify();
    }
}

impl Render for UsageHistoryView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let filtered =
            filter_history_sessions(&self.sessions, &self.selected_tool, &self.search_query);
        let kpi = compute_kpi_summary(&filtered);
        let max_session_tokens = filtered
            .iter()
            .map(DbSession::total_tokens)
            .max()
            .unwrap_or(0);
        let total_count = self.sessions.len();
        let filtered_count = filtered.len();

        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);
        let cyan = hsla(192.0 / 360.0, 0.85, 0.45, 1.0);

        let header = self.render_header(cx).into_any_element();
        let kpi_cards = self.render_kpi_cards(&kpi, cx).into_any_element();
        let filter_bar = self
            .render_filter_bar(filtered_count, total_count, cx)
            .into_any_element();
        let session_rows: Vec<AnyElement> = filtered
            .iter()
            .map(|session| self.render_session_row(session, max_session_tokens, cx))
            .collect();

        v_flex()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(header)
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .p_6()
                    .gap_4()
                    .when_some(self.error_message.clone(), |el, err| {
                        el.child(
                            div()
                                .w_full()
                                .p_3()
                                .rounded(theme.radius)
                                .border_1()
                                .border_color(theme.danger)
                                .text_xs()
                                .text_color(theme.danger)
                                .child(format!("Database error: {err}")),
                        )
                    })
                    .child(kpi_cards)
                    .child(filter_bar)
                    // Accordion Table Card
                    .child(
                        v_flex()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .rounded(theme.radius)
                            .border_1()
                            .border_color(theme.border)
                            .overflow_hidden()
                            // Column headers
                            .child(
                                h_flex()
                                    .w_full()
                                    .px_4()
                                    .py_2p5()
                                    .items_center()
                                    .gap_3()
                                    .bg(theme.sidebar)
                                    .border_b_1()
                                    .border_color(theme.border)
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.muted_foreground)
                                    .child(div().w(px(195.)).child("Tool"))
                                    .child(div().w(px(140.)).child("Context"))
                                    .child(div().w(px(130.)).child("Timestamp"))
                                    .child(
                                        h_flex()
                                            .flex_1()
                                            .min_w(px(180.))
                                            .items_center()
                                            .justify_between()
                                            .pr_2()
                                            .child("Context Size Visualizer")
                                            .child(
                                                h_flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .font_weight(FontWeight::NORMAL)
                                                    .child(
                                                        h_flex()
                                                            .items_center()
                                                            .gap_1()
                                                            .child(
                                                                div()
                                                                    .size(px(6.))
                                                                    .rounded_full()
                                                                    .bg(green),
                                                            )
                                                            .child("In"),
                                                    )
                                                    .child(
                                                        h_flex()
                                                            .items_center()
                                                            .gap_1()
                                                            .child(
                                                                div()
                                                                    .size(px(6.))
                                                                    .rounded_full()
                                                                    .bg(cyan),
                                                            )
                                                            .child("Out"),
                                                    ),
                                            ),
                                    )
                                    .child(div().w(px(135.)).child("Produced"))
                                    .child(div().w(px(135.)).child("Accepted")),
                            )
                            // Scrollable rows or empty state
                            .child(if session_rows.is_empty() {
                                v_flex()
                                    .flex_1()
                                    .w_full()
                                    .items_center()
                                    .justify_center()
                                    .gap_2()
                                    .p_8()
                                    .child(
                                        Icon::new(LucideIcon::ChartBar)
                                            .large()
                                            .text_color(theme.muted_foreground),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme.foreground)
                                            .child(if self.sessions.is_empty() {
                                                "No usage history recorded yet"
                                            } else {
                                                "No sessions match your filter"
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child(if self.sessions.is_empty() {
                                                "Run any tool (T-Shirt Estimator, Story Writer, Test Case Writer, Story Elaborator, or PR Reviewer) to populate token telemetry."
                                            } else {
                                                "Try clearing the search query or selecting 'All Tools'."
                                            }),
                                    )
                                    .into_any_element()
                            } else {
                                v_flex()
                                    .id("usage-history-session-list")
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .overflow_y_scrollbar()
                                    .children(session_rows)
                                    .into_any_element()
                            }),
                    ),
            )
    }
}
