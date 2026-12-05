use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, Size, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use super::{GuideBadgePlacement, GuideBadgeTone, has_tool_guide, tool_guide_for};
use crate::app_state::{ActiveView, AppState, GuideModalState};

pub fn render_tool_guide_button(
    id: &'static str,
    view: ActiveView,
    app_state: Entity<AppState>,
) -> Option<AnyElement> {
    if !has_tool_guide(view) {
        return None;
    }

    Some(
        div()
            .id((id, 0usize))
            .flex_shrink_0()
            .tooltip(|window, cx| Tooltip::new("Tool Guide").build(window, cx))
            .child(
                Button::new(id)
                    .ghost()
                    .small()
                    .icon(Icon::new(LucideIcon::CircleQuestionMark).small())
                    .on_click(move |_, window, cx| {
                        open_tool_guide_modal(view, app_state.clone(), window, cx);
                    }),
            )
            .into_any_element(),
    )
}

pub fn open_tool_guide_modal(
    view: ActiveView,
    app_state: Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(guide) = tool_guide_for(view) else {
        return;
    };
    if app_state.read(cx).guide_modal_state.is_some() {
        return;
    }

    app_state.update(cx, |state, cx| {
        state.guide_modal_state = Some(GuideModalState { view, step: 0 });
        state.mark_tool_guide_seen(view);
        cx.notify();
    });

    window.open_dialog(cx, move |dialog, _window, cx| {
        let total_steps = guide.steps.len();
        let current_step_idx = app_state
            .read(cx)
            .guide_modal_state
            .filter(|s| s.view == view)
            .map(|s| s.step.min(total_steps.saturating_sub(1)))
            .unwrap_or(0);
        let step = &guide.steps[current_step_idx];
        let is_multi_step = total_steps > 1;
        let is_first = current_step_idx == 0;
        let is_last = current_step_idx + 1 >= total_steps;

        let theme = cx.theme();
        let app_state_for_close = app_state.clone();
        let app_state_for_next = app_state.clone();
        let app_state_for_done = app_state.clone();

        let step_tabs =
            h_flex()
                .w_full()
                .gap_1p5()
                .flex_wrap()
                .children(guide.steps.iter().enumerate().map(|(idx, s)| {
                    let is_active = idx == current_step_idx;
                    let app_state_for_tab = app_state.clone();
                    h_flex()
                        .id(("tool-guide-tab", idx))
                        .items_center()
                        .gap_1p5()
                        .px_2p5()
                        .py_1()
                        .rounded(theme.radius)
                        .border_1()
                        .border_color(if is_active {
                            theme.primary.opacity(0.45)
                        } else {
                            theme.border
                        })
                        .bg(if is_active {
                            theme.primary.opacity(0.12)
                        } else {
                            theme.sidebar
                        })
                        .text_xs()
                        .font_weight(if is_active {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(if is_active {
                            theme.primary
                        } else {
                            theme.muted_foreground
                        })
                        .cursor_pointer()
                        .hover(|st| st.bg(theme.secondary_hover))
                        .on_click(move |_, _, cx| {
                            app_state_for_tab.update(cx, |state, cx| {
                                state.guide_modal_state = Some(GuideModalState { view, step: idx });
                                cx.notify();
                            });
                        })
                        .child(format!("{}. {}", idx + 1, s.nav_label))
                }));

        let flow_strip = (!step.flow_stages.is_empty()).then(|| {
            let mut row = h_flex()
                .w_full()
                .items_center()
                .flex_wrap()
                .gap_1p5()
                .p_2p5()
                .rounded(theme.radius)
                .border_1()
                .border_color(theme.border)
                .bg(theme.background);

            for (idx, stage) in step.flow_stages.iter().enumerate() {
                if idx > 0 {
                    row = row.child(
                        Icon::new(LucideIcon::ArrowRight)
                            .xsmall()
                            .text_color(theme.muted_foreground),
                    );
                }
                row = row.child(
                    div()
                        .px_2()
                        .py_0p5()
                        .rounded(theme.radius)
                        .bg(theme.secondary)
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.foreground)
                        .child(*stage),
                );
            }
            row
        });

        let render_badge = |label: &'static str, tone: GuideBadgeTone, fixed_width: bool| {
            let col = tone.color(theme);
            let pill = div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .px_2()
                .py_0p5()
                .rounded(px(4.))
                .border_1()
                .border_color(col.opacity(0.4))
                .bg(col.opacity(0.12))
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(col)
                .child(label);
            if fixed_width {
                pill.w(px(78.)).into_any_element()
            } else {
                pill.into_any_element()
            }
        };

        let item_rows = step.items.iter().map(|item| {
            let leading: AnyElement = if item.badge_placement == GuideBadgePlacement::LeadingFixed
                && let Some((label, tone)) = item.badge
            {
                render_badge(label, tone, true)
            } else if let Some(icon) = item.icon {
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .size(px(24.))
                    .rounded(theme.radius)
                    .bg(theme.secondary)
                    .text_color(theme.primary)
                    .child(Icon::new(icon).small())
                    .into_any_element()
            } else {
                div().size(px(8.)).into_any_element()
            };

            let trailing_badge = (item.badge_placement == GuideBadgePlacement::Trailing)
                .then_some(item.badge)
                .flatten()
                .map(|(label, tone)| render_badge(label, tone, false));

            h_flex()
                .w_full()
                .items_start()
                .gap_3()
                .p_2p5()
                .rounded(theme.radius)
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .child(leading)
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.foreground)
                                        .child(item.title),
                                )
                                .when_some(trailing_badge, |row, badge| row.child(badge)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(item.description),
                        ),
                )
        });

        let step_card = v_flex()
            .w_full()
            .p_4()
            .gap_3()
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .child(
                h_flex()
                    .items_center()
                    .gap_2p5()
                    .child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .justify_center()
                            .size(px(28.))
                            .rounded(theme.radius)
                            .bg(theme.primary.opacity(0.12))
                            .text_color(theme.primary)
                            .child(Icon::new(step.icon).small()),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(step.title),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(step.summary),
            )
            .when_some(flow_strip, |card, strip| card.child(strip))
            .child(v_flex().gap_2().children(item_rows))
            .when_some(step.tip, |card, tip| {
                card.child(
                    h_flex()
                        .items_start()
                        .gap_2()
                        .p_2p5()
                        .rounded(theme.radius)
                        .border_1()
                        .border_color(theme.primary.opacity(0.35))
                        .bg(theme.primary.opacity(0.08))
                        .child(
                            Icon::new(LucideIcon::Info)
                                .small()
                                .text_color(theme.primary)
                                .flex_shrink_0(),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .text_color(theme.foreground)
                                .child(tip),
                        ),
                )
            });

        let body = v_flex()
            .w_full()
            .gap_3()
            .when(is_multi_step, |col| col.child(step_tabs))
            .child(step_card);

        let dots = h_flex()
            .items_center()
            .gap_1p5()
            .children((0..total_steps).map(|idx| {
                let is_active = idx == current_step_idx;
                let app_state_for_dot = app_state.clone();
                div()
                    .id(("tool-guide-dot", idx))
                    .h(px(6.))
                    .w(if is_active { px(18.) } else { px(6.) })
                    .rounded_full()
                    .bg(if is_active {
                        theme.primary
                    } else {
                        theme.muted_foreground.opacity(0.35)
                    })
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        app_state_for_dot.update(cx, |state, cx| {
                            state.guide_modal_state = Some(GuideModalState { view, step: idx });
                            cx.notify();
                        });
                    })
            }));

        let primary_btn = if is_last {
            Button::new("tool-guide-done")
                .primary()
                .icon(Icon::new(LucideIcon::Check).small())
                .label("Done")
                .on_click(move |_, window, cx| {
                    app_state_for_done.update(cx, |state, cx| {
                        state.guide_modal_state = None;
                        state.mark_tool_guide_seen(view);
                        cx.notify();
                    });
                    window.close_dialog(cx);
                })
        } else {
            Button::new("tool-guide-next")
                .primary()
                .icon(Icon::new(LucideIcon::ArrowRight).small())
                .label("Next")
                .on_click(move |_, _, cx| {
                    app_state_for_next.update(cx, |state, cx| {
                        let next_step = (current_step_idx + 1).min(total_steps.saturating_sub(1));
                        state.guide_modal_state = Some(GuideModalState {
                            view,
                            step: next_step,
                        });
                        cx.notify();
                    });
                })
        };

        dialog
            .w(px(660.))
            .overlay_closable(true)
            .close_button(true)
            .on_close(move |_, _, cx| {
                app_state_for_close.update(cx, |state, cx| {
                    state.guide_modal_state = None;
                    state.mark_tool_guide_seen(view);
                    cx.notify();
                });
            })
            .title(
                h_flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .pr_6()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Icon::new(view.icon())
                                    .with_size(Size::Medium)
                                    .text_color(theme.primary),
                            )
                            .child(guide.title),
                    )
                    .when(is_multi_step, |row| {
                        row.child(
                            div()
                                .px_2()
                                .py_0p5()
                                .rounded(theme.radius)
                                .bg(theme.secondary)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.muted_foreground)
                                .child(format!("{} / {}", current_step_idx + 1, total_steps)),
                        )
                    }),
            )
            .child(body)
            .footer(
                h_flex()
                    .w_full()
                    .items_center()
                    .when(is_multi_step, |row| row.justify_between().child(dots))
                    .when(!is_multi_step, |row| row.justify_end())
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .when(is_multi_step, |row| {
                                let app_state_for_back = app_state.clone();
                                row.child(
                                    Button::new("tool-guide-back")
                                        .ghost()
                                        .disabled(is_first)
                                        .icon(Icon::new(LucideIcon::ArrowLeft).small())
                                        .label("Back")
                                        .on_click(move |_, _, cx| {
                                            app_state_for_back.update(cx, |state, cx| {
                                                let prev_step = current_step_idx.saturating_sub(1);
                                                state.guide_modal_state = Some(GuideModalState {
                                                    view,
                                                    step: prev_step,
                                                });
                                                cx.notify();
                                            });
                                        }),
                                )
                            })
                            .child(primary_btn),
                    ),
            )
    });
}
