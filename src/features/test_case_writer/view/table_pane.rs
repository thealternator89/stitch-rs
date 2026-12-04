use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::{ScrollableElement as _, ScrollbarAxis};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, Theme, h_flex, v_flex,
};
use gpui_kit::{
    AnyElement, AppContext as _, Context, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    div, hsla, prelude::FluentBuilder as _, px, relative,
};

use crate::ui::components::{render_context_pill, render_fetched_ticket_card};

use super::TestCaseWriterView;
use super::state::{DragRowPreview, DraggedTestCaseRow, PublishAction, TestCaseRow};

const TABLE_SCROLL_PADDING_PX: f32 = 16.0;
const MIN_TABLE_WIDTH_PX: f32 = 620.0;
const MIN_TABLE_WRAPPER_WIDTH_PX: f32 = MIN_TABLE_WIDTH_PX + (TABLE_SCROLL_PADDING_PX * 2.0);
const COL_ID_WIDTH_PX: f32 = 60.0;
const COL_PRIORITY_WIDTH_PX: f32 = 76.0;
const COL_ACTIONS_WIDTH_PX: f32 = 104.0;
const PROSE_COLUMNS: &[(f32, &str)] = &[
    (0.26, "Description"),
    (0.21, "Pre-conditions"),
    (0.30, "Steps"),
    (0.23, "Expected Result"),
];

impl TestCaseWriterView {
    pub(super) fn render_context_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let ticket_id = self
            .fetched_ticket
            .as_ref()
            .and_then(|t| t.id.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| self.selected_ticket_id.clone());
        let title_line = self
            .fetched_ticket
            .as_ref()
            .map(|t| t.title.clone())
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| match ticket_id.as_deref() {
                Some(id) if self.fetching_ticket => format!("Fetching ticket #{id}..."),
                Some(id) => format!("Ticket #{id}"),
                None => "Test Case Generation".to_string(),
            });
        let additional_context = self
            .additional_context_input
            .read(cx)
            .value()
            .trim()
            .to_string();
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
                                    .when_some(ticket_id, |row, id| {
                                        row.child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(theme.primary)
                                                .child(format!("#{id}")),
                                        )
                                    })
                                    .child(render_context_pill(
                                        LucideIcon::Cpu,
                                        self.selected_model.clone(),
                                        false,
                                        cx,
                                    )),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(title_line),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .flex_shrink_0()
                            .child(
                                Button::new("tc-toggle-context")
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
                            .when(self.is_generating, |row| {
                                row.child(
                                    Button::new("cancel-test-cases")
                                        .danger()
                                        .small()
                                        .icon(Icon::new(LucideIcon::Square).small())
                                        .label("Cancel")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.cancel_generation(cx);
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
                        .when(!additional_context.is_empty(), |col| {
                            col.child(
                                v_flex()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.muted_foreground)
                                            .child("Additional Context"),
                                    )
                                    .child(
                                        div()
                                            .max_h(px(100.))
                                            .overflow_y_scrollbar()
                                            .p_2p5()
                                            .rounded(theme.radius)
                                            .border_1()
                                            .border_color(theme.border)
                                            .bg(theme.sidebar)
                                            .text_xs()
                                            .text_color(theme.foreground)
                                            .child(additional_context),
                                    ),
                            )
                        })
                        .child(if let Some(ticket) = self.fetched_ticket.clone() {
                            render_fetched_ticket_card(ticket, &theme).into_any_element()
                        } else {
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("Fetching ticket details...")
                                .into_any_element()
                        }),
                )
            })
    }

    pub(super) fn render_right_pane(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let active_count = self.active_test_case_count();
        let deleted_count = self.rows.len().saturating_sub(active_count);
        let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);
        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);
        let red = hsla(0.0, 0.78, 0.55, 1.0);

        let usage_summary = self.generation_usage.as_ref().and_then(|u| {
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

        let is_posting = self.posting_action.is_some();

        v_flex()
            .size_full()
            .bg(theme.background)
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .px_6()
                    .py_3()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        h_flex()
                            .min_w_0()
                            .items_center()
                            .gap_2()
                            .child(Icon::new(LucideIcon::ClipboardList).small())
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Generated Test Cases"),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded(theme.radius)
                                    .bg(theme.secondary)
                                    .border_1()
                                    .border_color(theme.border)
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(active_count.to_string()),
                            )
                            .when(deleted_count > 0, |row| {
                                row.child(
                                    div()
                                        .px_2()
                                        .py_0p5()
                                        .rounded(theme.radius)
                                        .bg(theme.secondary)
                                        .border_1()
                                        .border_color(theme.border)
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(format!("{deleted_count} deleted")),
                                )
                            })
                            .when(self.test_cases_modified, |row| {
                                row.child(
                                    div()
                                        .px_2()
                                        .py_0p5()
                                        .rounded(theme.radius)
                                        .border_1()
                                        .border_color(amber.opacity(0.4))
                                        .bg(amber.opacity(0.1))
                                        .text_xs()
                                        .text_color(amber)
                                        .child("Modified"),
                                )
                            }),
                    )
                    .child(
                        h_flex()
                            .min_w_0()
                            .items_center()
                            .gap_3()
                            .when_some(usage_summary, |row, summary| {
                                row.child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(summary),
                                )
                            })
                            .when(active_count > 0, |row| {
                                row.child(
                                    div().flex_shrink_0().child(
                                        Button::new("tc-copy-table")
                                            .small()
                                            .disabled(self.is_generating)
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
                                                "Copy Table"
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.copy_table(cx);
                                            })),
                                    ),
                                )
                            }),
                    ),
            )
            .child(div().flex_1().min_h_0().min_w_0().w_full().overflow_hidden().child(
                if self.rows.is_empty() && self.is_generating {
                    v_flex()
                        .size_full()
                        .p_8()
                        .items_center()
                        .justify_center()
                        .gap_3()
                        .child(Spinner::new().large().color(theme.primary))
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(if self.fetching_ticket {
                                    "Fetching Ticket Details..."
                                } else {
                                    "Streaming test cases from Copilot..."
                                }),
                        )
                        .child(
                            div()
                                .max_w(px(440.))
                                .text_center()
                                .text_sm()
                                .text_color(theme.muted_foreground)
                                .child("Test scenarios are progressively parsed and rendered as structured table rows."),
                        )
                        .into_any_element()
                } else if self.rows.is_empty() {
                    div().into_any_element()
                } else {
                    self.render_test_case_table(&theme, cx).into_any_element()
                },
            ))
            .when(!self.rows.is_empty(), |pane| {
                pane.child(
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
                            div().flex_1().min_w_0().child(
                                if let Some(feedback) = &self.publish_feedback {
                                    let (color, icon, msg) = match feedback {
                                        Ok(m) => (green, LucideIcon::Check, m.clone()),
                                        Err(e) => (red, LucideIcon::CircleAlert, e.clone()),
                                    };
                                    h_flex()
                                        .items_center()
                                        .gap_1p5()
                                        .text_xs()
                                        .text_color(color)
                                        .child(Icon::new(icon).small())
                                        .child(div().flex_1().min_w_0().truncate().child(msg))
                                        .into_any_element()
                                } else {
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child("Tip: drag the grip handle, click ↑/↓, or press Alt+↑/↓ on a selected row to reorder.")
                                        .into_any_element()
                                },
                            ),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .flex_shrink_0()
                                .child(
                                    Button::new("tc-add-comment")
                                        .small()
                                        .disabled(self.is_generating || is_posting || active_count == 0)
                                        .loading(self.posting_action == Some(PublishAction::Comment))
                                        .icon(Icon::new(LucideIcon::MessageSquare).small())
                                        .label("Add as Comment")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.publish_test_cases(PublishAction::Comment, window, cx);
                                        })),
                                )
                                .child(
                                    Button::new("tc-add-task")
                                        .primary()
                                        .small()
                                        .disabled(self.is_generating || is_posting || active_count == 0)
                                        .loading(self.posting_action == Some(PublishAction::Task))
                                        .icon(Icon::new(LucideIcon::ListTodo).small())
                                        .label("Add as Testing Task")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.publish_test_cases(PublishAction::Task, window, cx);
                                        })),
                                ),
                        ),
                )
            })
    }

    fn render_test_case_table(&self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let total = self.rows.len();
        let mut active_num = 0usize;
        let mut row_elements: Vec<AnyElement> = Vec::with_capacity(total + 1);

        for (index, row) in self.rows.iter().enumerate() {
            if row.data.deleted {
                row_elements.push(self.render_deleted_row(index, row.uid, theme, cx));
            } else {
                active_num += 1;
                let display_id = format!("TC-{active_num}");
                row_elements.push(self.render_active_row(
                    index,
                    row,
                    &display_id,
                    total,
                    theme,
                    cx,
                ));
            }
        }

        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .child(
                // Keep `#tc-table-scroll` as a Block `div()` (`Display::Block`), not flex:
                // in Taffy's block layout, the inner wrapper resolves to `max(viewport_width, min_w)`
                // (definite width so prose wraps) and `height: auto` (so vertical scrolling works).
                div()
                    .id("tc-table-scroll")
                    .track_focus(&self.table_focus_handle)
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                        this.handle_table_key_down(event, cx);
                    }))
                    .size_full()
                    .overflow_scroll()
                    .track_scroll(&self.table_scroll_handle)
                    .child(
                        div()
                            .w_full()
                            .min_w(px(MIN_TABLE_WRAPPER_WIDTH_PX))
                            .p(px(TABLE_SCROLL_PADDING_PX))
                            .child(
                                v_flex()
                                    .w_full()
                                    .rounded(theme.radius_lg)
                                    .border_1()
                                    .border_color(theme.border)
                                    .bg(theme.background)
                                    .overflow_hidden()
                                    .child(render_table_header(theme))
                                    .children(row_elements)
                                    .when(self.is_generating, |table| {
                                        table.child(
                                            h_flex()
                                                .items_center()
                                                .gap_2()
                                                .px_3()
                                                .py_3()
                                                .border_t_1()
                                                .border_color(theme.border)
                                                .bg(theme.sidebar.opacity(0.6))
                                                .text_xs()
                                                .text_color(theme.muted_foreground)
                                                .child(Spinner::new().small().color(theme.primary))
                                                .child("Generating next test case..."),
                                        )
                                    }),
                            ),
                    ),
            )
            .scrollbar(&self.table_scroll_handle, ScrollbarAxis::Both)
    }

    fn render_active_row(
        &self,
        index: usize,
        row: &TestCaseRow,
        display_id: &str,
        total: usize,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let uid = row.uid;
        let is_selected = self.selected_row_uid == Some(uid);
        let is_generating = self.is_generating;
        let display_id_owned = display_id.to_string();
        let (prio_label, prio_color) = priority_badge_style(&row.data.priority, theme);
        let stripe_bg = if is_selected {
            theme.primary.opacity(0.08)
        } else if index % 2 == 1 {
            theme.sidebar.opacity(0.45)
        } else {
            theme.background
        };

        let drag_handle = div()
            .id(("tc-drag", uid))
            .p_1()
            .rounded(theme.radius)
            .text_color(if is_generating {
                theme.muted_foreground.opacity(0.4)
            } else {
                theme.muted_foreground
            })
            .when(!is_generating, |el| {
                el.cursor_grab()
                    .hover(|s| s.bg(theme.secondary).text_color(theme.foreground))
                    .on_drag(
                        DraggedTestCaseRow {
                            from_index: index,
                            display_id: display_id_owned.clone(),
                            summary: row.data.description.clone(),
                        },
                        |drag, _, _, cx| {
                            cx.new(|_| DragRowPreview {
                                display_id: drag.display_id.clone(),
                                summary: drag.summary.clone(),
                            })
                        },
                    )
            })
            .child(Icon::new(LucideIcon::GripVertical).xsmall());

        h_flex()
            .id(("tc-row", uid))
            .w_full()
            .items_start()
            .border_t_1()
            .border_color(theme.border)
            .bg(stripe_bg)
            .hover(|s| {
                if is_selected {
                    s
                } else {
                    s.bg(theme.secondary.opacity(0.35))
                }
            })
            .drag_over::<DraggedTestCaseRow>(move |style, dragged, _, cx| {
                if is_generating || dragged.from_index == index {
                    return style;
                }
                let primary = cx.theme().primary;
                let base = style.bg(primary.opacity(0.1)).border_color(primary);
                if dragged.from_index < index {
                    base.border_b_2()
                } else {
                    base.border_t_2()
                }
            })
            .on_drop(
                cx.listener(move |this, dragged: &DraggedTestCaseRow, _, cx| {
                    this.move_row(dragged.from_index, index, cx);
                }),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.selected_row_uid = Some(uid);
                window.focus(&this.table_focus_handle, cx);
                cx.notify();
            }))
            .child(
                div()
                    .w(px(COL_ID_WIDTH_PX))
                    .flex_shrink_0()
                    .min_w_0()
                    .px_2()
                    .py_2p5()
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.primary)
                    .whitespace_nowrap()
                    .child(display_id_owned),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .items_start()
                    .child(table_text_cell(
                        PROSE_COLUMNS[0].0,
                        row.data.description.clone(),
                        theme.foreground,
                    ))
                    .child(table_text_cell(
                        PROSE_COLUMNS[1].0,
                        if row.data.pre_conditions.is_empty() {
                            "—".to_string()
                        } else {
                            row.data.pre_conditions.clone()
                        },
                        theme.muted_foreground,
                    ))
                    .child(table_text_cell(
                        PROSE_COLUMNS[2].0,
                        row.data.steps.clone(),
                        theme.foreground,
                    ))
                    .child(table_text_cell(
                        PROSE_COLUMNS[3].0,
                        row.data.expected_result.clone(),
                        theme.foreground,
                    )),
            )
            .child(
                h_flex()
                    .w(px(COL_PRIORITY_WIDTH_PX))
                    .flex_shrink_0()
                    .min_w_0()
                    .px_2()
                    .py_2()
                    .child(
                        div()
                            .px_2()
                            .py_0p5()
                            .rounded(theme.radius)
                            .border_1()
                            .border_color(prio_color.opacity(0.45))
                            .bg(prio_color.opacity(0.14))
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(prio_color)
                            .truncate()
                            .child(prio_label),
                    ),
            )
            .child(
                h_flex()
                    .w(px(COL_ACTIONS_WIDTH_PX))
                    .flex_shrink_0()
                    .min_w_0()
                    .px_1p5()
                    .py_2()
                    .items_center()
                    .justify_end()
                    .gap_0p5()
                    .child(
                        Button::new(("tc-move-up", uid))
                            .ghost()
                            .xsmall()
                            .disabled(is_generating || index == 0)
                            .icon(Icon::new(LucideIcon::ChevronUp).xsmall())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(target) = index.checked_sub(1) {
                                    this.move_row(index, target, cx);
                                }
                            })),
                    )
                    .child(
                        Button::new(("tc-move-down", uid))
                            .ghost()
                            .xsmall()
                            .disabled(is_generating || index + 1 >= total)
                            .icon(Icon::new(LucideIcon::ChevronDown).xsmall())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.move_row(index, index + 1, cx);
                            })),
                    )
                    .child(
                        Button::new(("tc-delete", uid))
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(LucideIcon::Trash).xsmall())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.delete_row(index, cx);
                            })),
                    )
                    .child(drag_handle),
            )
            .into_any_element()
    }

    fn render_deleted_row(
        &self,
        index: usize,
        uid: usize,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_generating = self.is_generating;
        h_flex()
            .id(("tc-row-deleted", uid))
            .w_full()
            .items_center()
            .border_t_1()
            .border_color(theme.border)
            .bg(theme.secondary.opacity(0.45))
            .drag_over::<DraggedTestCaseRow>(move |style, dragged, _, cx| {
                if is_generating || dragged.from_index == index {
                    return style;
                }
                let primary = cx.theme().primary;
                let base = style.bg(primary.opacity(0.1)).border_color(primary);
                if dragged.from_index < index {
                    base.border_b_2()
                } else {
                    base.border_t_2()
                }
            })
            .on_drop(
                cx.listener(move |this, dragged: &DraggedTestCaseRow, _, cx| {
                    this.move_row(dragged.from_index, index, cx);
                }),
            )
            .child(
                div()
                    .w(px(COL_ID_WIDTH_PX))
                    .flex_shrink_0()
                    .px_2()
                    .py_2()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child("-"),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .px_2()
                    .py_2()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(Icon::new(LucideIcon::Trash).xsmall())
                    .child("Test scenario deleted."),
            )
            .child(
                h_flex()
                    .w(px(COL_ACTIONS_WIDTH_PX))
                    .flex_shrink_0()
                    .px_2()
                    .py_1p5()
                    .justify_end()
                    .child(
                        Button::new(("tc-undo", uid))
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(LucideIcon::Undo2).xsmall())
                            .label("Undo")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.restore_row(index, cx);
                            })),
                    ),
            )
            .into_any_element()
    }
}

fn render_table_header(theme: &Theme) -> impl IntoElement {
    h_flex()
        .w_full()
        .items_center()
        .bg(theme.secondary)
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.muted_foreground)
        .child(
            div()
                .w(px(COL_ID_WIDTH_PX))
                .flex_shrink_0()
                .min_w_0()
                .px_2()
                .py_2p5()
                .child("ID"),
        )
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .children(PROSE_COLUMNS.iter().map(|&(width_frac, label)| {
                    div()
                        .w(relative(width_frac))
                        .flex_shrink_0()
                        .min_w_0()
                        .overflow_hidden()
                        .px_2()
                        .py_2p5()
                        .child(label)
                })),
        )
        .child(
            div()
                .w(px(COL_PRIORITY_WIDTH_PX))
                .flex_shrink_0()
                .min_w_0()
                .px_2()
                .py_2p5()
                .child("Priority"),
        )
        .child(
            div()
                .w(px(COL_ACTIONS_WIDTH_PX))
                .flex_shrink_0()
                .min_w_0()
                .px_2()
                .py_2p5()
                .text_right()
                .child("Actions"),
        )
}

fn table_text_cell(
    width_frac: f32,
    text: impl Into<SharedString>,
    color: Hsla,
) -> impl IntoElement {
    div()
        .w(relative(width_frac))
        .flex_shrink_0()
        .min_w_0()
        .overflow_hidden()
        .px_2()
        .py_2p5()
        .text_xs()
        .text_color(color)
        .child(text.into())
}

fn priority_badge_style(raw_priority: &str, theme: &Theme) -> (String, Hsla) {
    let trimmed = raw_priority.trim();
    let label = if trimmed.is_empty() {
        "Medium".to_string()
    } else {
        trimmed.to_string()
    };
    let color = match label.to_ascii_lowercase().as_str() {
        "high" => hsla(0.0, 0.78, 0.55, 1.0),
        "medium" => hsla(38.0 / 360.0, 0.92, 0.50, 1.0),
        _ => theme.muted_foreground,
    };
    (label, color)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prose_column_fractions_sum_to_one() {
        let sum: f32 = PROSE_COLUMNS.iter().map(|(frac, _)| *frac).sum();
        assert!((sum - 1.0).abs() < 1e-5, "PROSE_COLUMNS sum was {sum}");
    }

    #[test]
    fn min_table_wrapper_fits_within_min_window_with_expanded_sidebar() {
        const MIN_WINDOW_WIDTH_PX: f32 = 900.0;
        const EXPANDED_SIDEBAR_WIDTH_PX: f32 = 224.0;
        let available_pane_width = MIN_WINDOW_WIDTH_PX - EXPANDED_SIDEBAR_WIDTH_PX;
        assert!(
            MIN_TABLE_WRAPPER_WIDTH_PX <= available_pane_width,
            "MIN_TABLE_WRAPPER_WIDTH_PX ({MIN_TABLE_WRAPPER_WIDTH_PX}) exceeds minimum pane width ({available_pane_width})"
        );
    }

    #[test]
    fn min_table_width_leaves_meaningful_prose_width() {
        let fixed_cols_width = COL_ID_WIDTH_PX + COL_PRIORITY_WIDTH_PX + COL_ACTIONS_WIDTH_PX;
        let remaining_prose_width = MIN_TABLE_WIDTH_PX - fixed_cols_width;
        assert!(
            remaining_prose_width >= 360.0,
            "remaining prose width ({remaining_prose_width}) is below 360px"
        );
    }
}
