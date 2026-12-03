use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, Size, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, hsla, prelude::FluentBuilder as _, px, rgb,
};

use crate::ui::components::{
    MarkdownView, display_repo_name, render_context_pill, render_inline_error_box,
    summarize_single_line,
};

use super::TShirtEstimatorView;
use super::state::EstimatorStage;

impl TShirtEstimatorView {
    pub(super) fn render_start_screen(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let worktree_enabled = self.app_state.read(cx).settings.git_worktree_enabled;
        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);
        let can_start = !self.description_input.read(cx).value().trim().is_empty()
            && !self.repo_path_input.read(cx).value().trim().is_empty();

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
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.foreground)
                                    .child("Proposed Change Description"),
                            )
                            .child(Textarea::new(&self.description_input).h(px(190.))),
                    )
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.foreground)
                                    .child("Local Repository Path"),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .child(Input::new(&self.repo_path_input)),
                                    )
                                    .child(
                                        Button::new("browse-tshirt-repo")
                                            .small()
                                            .icon(Icon::new(LucideIcon::FolderOpen).small())
                                            .label("Browse")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.browse_repo_dir(window, cx);
                                            })),
                                    ),
                            ),
                    )
                    .when(worktree_enabled, |col| {
                        col.child(
                            v_flex()
                                .gap_1p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.foreground)
                                        .child("Git Branch"),
                                )
                                .child(Input::new(&self.branch_input))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child("Analyzed inside an isolated temporary Git worktree."),
                                ),
                        )
                    })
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
                        Button::new("start-tshirt-estimation")
                            .primary()
                            .w_full()
                            .disabled(!can_start)
                            .icon(Icon::new(LucideIcon::Play).small())
                            .label("Start Estimation")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.start_estimation(window, cx);
                            })),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn render_context_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let is_estimating = matches!(self.stage, EstimatorStage::Estimating);
        let worktree_enabled = self.app_state.read(cx).settings.git_worktree_enabled;
        let repo_raw = self.repo_path_input.read(cx).value().trim().to_string();
        let repo_name = display_repo_name(&repo_raw);
        let branch_display = {
            let raw = self.branch_input.read(cx).value().trim().to_string();
            if raw.is_empty() {
                "develop".to_string()
            } else {
                raw
            }
        };
        let description_raw = self.description_input.read(cx).value().trim().to_string();
        let description_summary = summarize_single_line(&description_raw, 140);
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
                                    .when(!repo_name.is_empty(), |row| {
                                        row.child(render_context_pill(
                                            LucideIcon::Folder,
                                            repo_name,
                                            false,
                                            cx,
                                        ))
                                    })
                                    .when(worktree_enabled, |row| {
                                        row.child(render_context_pill(
                                            LucideIcon::GitMerge,
                                            branch_display.clone(),
                                            true,
                                            cx,
                                        ))
                                    })
                                    .child(render_context_pill(
                                        LucideIcon::Cpu,
                                        self.selected_model.clone(),
                                        false,
                                        cx,
                                    )),
                            )
                            .when(!description_summary.is_empty(), |col| {
                                col.child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .truncate()
                                        .child(description_summary),
                                )
                            }),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .flex_shrink_0()
                            .child(
                                Button::new("tshirt-toggle-context")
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
                            .when(is_estimating, |row| {
                                row.child(
                                    Button::new("cancel-tshirt-estimation")
                                        .danger()
                                        .small()
                                        .disabled(self.is_cancelling)
                                        .loading(self.is_cancelling)
                                        .icon(Icon::new(LucideIcon::Square).small())
                                        .label(if self.is_cancelling {
                                            "Cancelling..."
                                        } else {
                                            "Cancel"
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.cancel_estimation(cx);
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
                        .child(
                            h_flex()
                                .flex_wrap()
                                .items_center()
                                .gap_4()
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_1p5()
                                        .text_xs()
                                        .child(
                                            div()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme.muted_foreground)
                                                .child("Repository:"),
                                        )
                                        .child(
                                            div()
                                                .font_family(theme.mono_font_family.clone())
                                                .text_color(theme.foreground)
                                                .child(repo_raw),
                                        ),
                                )
                                .when(worktree_enabled, |row| {
                                    row.child(
                                        h_flex()
                                            .items_center()
                                            .gap_1p5()
                                            .text_xs()
                                            .child(
                                                div()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme.muted_foreground)
                                                    .child("Branch:"),
                                            )
                                            .child(
                                                div()
                                                    .font_family(theme.mono_font_family.clone())
                                                    .text_color(theme.foreground)
                                                    .child(branch_display),
                                            ),
                                    )
                                }),
                        )
                        .child(
                            v_flex()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.muted_foreground)
                                        .child("Proposed Change Description"),
                                )
                                .child(
                                    div()
                                        .max_h(px(160.))
                                        .overflow_y_scrollbar()
                                        .p_3()
                                        .rounded(theme.radius)
                                        .border_1()
                                        .border_color(theme.border)
                                        .bg(theme.sidebar)
                                        .text_xs()
                                        .text_color(theme.foreground)
                                        .child(description_raw),
                                ),
                        ),
                )
            })
    }

    fn render_terminal_box(&self, min_h: Option<f32>, cx: &App) -> impl IntoElement {
        let theme = cx.theme();
        let mono_font = theme.mono_font_family.clone();
        let terminal_bg = rgb(0x0f172a);
        let terminal_fg = rgb(0xe2e8f0);
        let terminal_muted = rgb(0x64748b);

        div()
            .relative()
            .w_full()
            .when_some(min_h, |el, h| el.h(px(h)))
            .when(min_h.is_none(), |el| el.flex_1().min_h_0())
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(theme.border)
            .bg(terminal_bg)
            .overflow_hidden()
            .child(
                v_flex()
                    .id("tshirt-terminal-scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.terminal_scroll_handle)
                    .p_4()
                    .gap_1p5()
                    .font_family(mono_font)
                    .text_xs()
                    .text_color(terminal_fg)
                    .when(self.status_logs.is_empty(), |col| {
                        col.child(
                            div()
                                .text_color(terminal_muted)
                                .child("> Waiting for Copilot output..."),
                        )
                    })
                    .children(self.status_logs.iter().map(|line| {
                        h_flex()
                            .items_start()
                            .gap_2()
                            .child(div().text_color(rgb(0x38bdf8)).child(">"))
                            .child(div().flex_1().min_w_0().child(line.clone()))
                    })),
            )
            .vertical_scrollbar(&self.terminal_scroll_handle)
    }

    pub(super) fn render_right_pane(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();

        match &self.stage {
            EstimatorStage::Idle => div().into_any_element(),

            EstimatorStage::Estimating => v_flex()
                .size_full()
                .p_5()
                .gap_3()
                .bg(theme.background)
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .child(Icon::new(LucideIcon::SquareTerminal).small())
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child("Live Exploration Console"),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(format!("{} event(s)", self.status_logs.len())),
                        ),
                )
                .child(self.render_terminal_box(None, cx))
                .child(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .py_2()
                        .rounded(theme.radius)
                        .bg(theme.sidebar)
                        .border_1()
                        .border_color(theme.border)
                        .child(Spinner::new().small().color(theme.primary))
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("Copilot is exploring the codebase..."),
                        ),
                )
                .into_any_element(),

            EstimatorStage::Completed(result) => {
                let result_for_copy = result.clone();
                let logs_chevron = if self.logs_expanded {
                    LucideIcon::ChevronDown
                } else {
                    LucideIcon::ChevronRight
                };

                v_flex()
                    .size_full()
                    .bg(theme.background)
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .px_6()
                            .py_3()
                            .border_b_1()
                            .border_color(theme.border)
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Estimation Complete"),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        Button::new("copy-tshirt-result")
                                            .ghost()
                                            .small()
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
                                                "Copy Result"
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.copy_result(&result_for_copy, cx);
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .overflow_hidden()
                            .child(
                                v_flex()
                                    .size_full()
                                    .overflow_y_scrollbar()
                                    .p_6()
                                    .gap_5()
                                    .child(
                                        h_flex()
                                            .p_5()
                                            .gap_5()
                                            .items_center()
                                            .rounded(theme.radius_lg)
                                            .border_1()
                                            .border_color(theme.border)
                                            .bg(theme.sidebar)
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .flex_shrink_0()
                                                    .size(px(90.))
                                                    .rounded(px(14.))
                                                    .bg(result.size.badge_color())
                                                    .text_color(rgb(0xffffff))
                                                    .text_3xl()
                                                    .font_weight(FontWeight::BOLD)
                                                    .child(result.size.label()),
                                            )
                                            .child(
                                                v_flex()
                                                    .gap_1()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(theme.muted_foreground)
                                                            .child("ESTIMATED SIZE"),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_lg()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .child(result.size.effort_hint()),
                                                    )
                                                    .when(
                                                        result.usage.input_tokens > 0
                                                            || result.usage.output_tokens > 0,
                                                        |col| {
                                                            col.child(
                                                                div()
                                                                    .pt_1()
                                                                    .text_xs()
                                                                    .text_color(
                                                                        theme.muted_foreground,
                                                                    )
                                                                    .child(format!(
                                                                        "Tokens: {} in / {} out{}",
                                                                        result.usage.input_tokens,
                                                                        result.usage.output_tokens,
                                                                        result
                                                                            .usage
                                                                            .model
                                                                            .as_deref()
                                                                            .map(|m| format!(
                                                                                " • {m}"
                                                                            ))
                                                                            .unwrap_or_default()
                                                                    )),
                                                            )
                                                        },
                                                    ),
                                            ),
                                    )
                                    .child(
                                        v_flex()
                                            .p_5()
                                            .gap_3()
                                            .rounded(theme.radius_lg)
                                            .border_1()
                                            .border_color(theme.border)
                                            .bg(theme.background)
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme.muted_foreground)
                                                    .child("REASONING & COMPLEXITY ANALYSIS"),
                                            )
                                            .child(
                                                MarkdownView::new(
                                                    "tshirt-reasoning-md",
                                                    result.reasoning.clone(),
                                                )
                                                .selectable(true),
                                            ),
                                    )
                                    .when(!self.status_logs.is_empty(), |col| {
                                        col.child(
                                            v_flex()
                                                .gap_2()
                                                .child(
                                                    h_flex()
                                                        .id("toggle-tshirt-logs")
                                                        .items_center()
                                                        .gap_1p5()
                                                        .px_2()
                                                        .py_1p5()
                                                        .rounded(theme.radius)
                                                        .cursor_pointer()
                                                        .hover(|s| s.bg(theme.secondary_hover))
                                                        .on_click(cx.listener(
                                                            |this, _, _, cx| {
                                                                this.logs_expanded =
                                                                    !this.logs_expanded;
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child(Icon::new(logs_chevron).small())
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_weight(FontWeight::MEDIUM)
                                                                .text_color(theme.muted_foreground)
                                                                .child(format!(
                                                                    "Agent Activity Log ({})",
                                                                    self.status_logs.len()
                                                                )),
                                                        ),
                                                )
                                                .when(self.logs_expanded, |col| {
                                                    col.child(
                                                        self.render_terminal_box(Some(220.0), cx),
                                                    )
                                                }),
                                        )
                                    }),
                            ),
                    )
                    .into_any_element()
            }

            EstimatorStage::Error(err_msg) => {
                let red = gpui_kit::hsla(0.0, 0.78, 0.55, 1.0);
                v_flex()
                    .size_full()
                    .p_6()
                    .gap_4()
                    .bg(theme.background)
                    .child(
                        v_flex()
                            .p_5()
                            .gap_3()
                            .rounded(theme.radius_lg)
                            .border_1()
                            .border_color(red.opacity(0.4))
                            .bg(red.opacity(0.06))
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .text_color(red)
                                    .child(Icon::new(LucideIcon::CircleAlert).with_size(Size::Medium))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("Estimation Failed"),
                                    ),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(theme.foreground)
                                    .child(err_msg.clone()),
                            )
                            .child(
                                h_flex()
                                    .pt_1()
                                    .gap_2()
                                    .child(
                                        Button::new("tshirt-error-retry")
                                            .primary()
                                            .small()
                                            .icon(Icon::new(LucideIcon::RefreshCw).small())
                                            .label("Retry")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.start_estimation(window, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("tshirt-error-edit-inputs")
                                            .ghost()
                                            .small()
                                            .icon(Icon::new(LucideIcon::Pencil).small())
                                            .label("Edit Inputs")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.stage = EstimatorStage::Idle;
                                                this.context_expanded = false;
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                    .when(!self.status_logs.is_empty(), |col| {
                        col.child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.muted_foreground)
                                .child("ACTIVITY LOG"),
                        )
                        .child(self.render_terminal_box(None, cx))
                    })
                    .into_any_element()
            }
        }
    }
}
