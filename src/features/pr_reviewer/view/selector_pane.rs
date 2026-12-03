use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, hsla, prelude::FluentBuilder as _,
};

use crate::features::settings::SettingsTab;
use crate::ui::components::render_inline_error_box;

use super::PrReviewerView;
use super::state::{PrSelectorTab, is_code_source_configured};

impl PrReviewerView {
    pub(super) fn render_selector_pane(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let settings = &self.app_state.read(cx).settings;
        let code_configured = is_code_source_configured(settings);
        let code_source_label = match settings.sources.code.as_str() {
            "azureDevOps" => "Azure DevOps",
            "github" => "GitHub",
            _ => "Unconfigured",
        };

        let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);
        let app_state_for_warn = self.app_state.clone();
        let filtered = self.filtered_prs(cx);
        let selected_pr_id = self.selected_pr.as_ref().map(|p| p.id.clone());
        let manual_non_empty = !self.manual_pr_input.read(cx).value().trim().is_empty();

        v_flex()
            .size_full()
            .bg(theme.sidebar)
            .p_5()
            .gap_4()
            .when(!code_configured, |col| {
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
                                .child("Configure Azure DevOps or GitHub and select Code Source in Settings > Connectors to list and inspect PRs."),
                        )
                        .child(
                            Button::new("pr-open-connectors")
                                .small()
                                .icon(Icon::new(LucideIcon::Plug).small())
                                .label("Open Connectors Settings")
                                .on_click(move |_, _, cx| {
                                    app_state_for_warn.update(cx, |state, cx| {
                                        state.navigate_to_settings_tab(SettingsTab::Connectors, cx);
                                        cx.notify();
                                    });
                                }),
                        ),
                )
            })
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(Icon::new(LucideIcon::GitPullRequest).small())
                            .child(format!("Select Pull Request ({code_source_label})")),
                    )
                    .when(self.active_tab != PrSelectorTab::Manual, |row| {
                        row.child(
                            Button::new("pr-refresh-list")
                                .ghost()
                                .xsmall()
                                .disabled(self.is_loading_prs)
                                .loading(self.is_loading_prs)
                                .icon(Icon::new(LucideIcon::RefreshCw).xsmall())
                                .label("Refresh")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.load_project_prs(window, cx);
                                })),
                        )
                    }),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_1p5()
                    .children(PrSelectorTab::ALL.iter().copied().map(|tab| {
                        let active = self.active_tab == tab;
                        let btn = Button::new(tab.id())
                            .small()
                            .label(tab.label())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.switch_selector_tab(tab, window, cx);
                            }));
                        if active { btn.primary() } else { btn.ghost() }
                    })),
            )
            .when_some(self.pr_list_error.clone(), |col, err| {
                col.child(render_inline_error_box(err, cx))
            })
            .child(if self.active_tab == PrSelectorTab::Manual {
                v_flex()
                    .gap_3()
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.foreground)
                                    .child(format!("{code_source_label} PR URL or ID")),
                            )
                            .child(Input::new(&self.manual_pr_input)),
                    )
                    .child(
                        Button::new("pr-load-manual")
                            .primary()
                            .w_full()
                            .disabled(self.is_loading_prs || !manual_non_empty)
                            .loading(self.is_loading_prs)
                            .icon(Icon::new(LucideIcon::Search).small())
                            .label("Load PR Details")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.handle_manual_pr_submit(window, cx);
                            })),
                    )
                    .into_any_element()
            } else {
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .gap_3()
                    .child(Input::new(&self.search_input))
                    .child(
                        div().flex_1().min_h_0().overflow_hidden().child(
                            if self.is_loading_prs {
                                v_flex()
                                    .py_8()
                                    .items_center()
                                    .justify_center()
                                    .gap_2()
                                    .child(Spinner::new().color(theme.primary))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child(format!("Querying {code_source_label}...")),
                                    )
                                    .into_any_element()
                            } else if filtered.is_empty() {
                                v_flex()
                                    .py_8()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child("No active PRs found matching the criteria."),
                                    )
                                    .into_any_element()
                            } else {
                                v_flex()
                                    .size_full()
                                    .overflow_y_scrollbar()
                                    .gap_2()
                                    .children(filtered.into_iter().enumerate().map(|(idx, pr)| {
                                        let is_selected = selected_pr_id
                                            .as_deref()
                                            .is_some_and(|id| id == pr.id);
                                        let pr_click = pr.clone();
                                        let branch_summary = if pr.source_branch.is_empty()
                                            && pr.target_branch.is_empty()
                                        {
                                            None
                                        } else {
                                            Some(format!(
                                                "{} -> {}",
                                                pr.source_branch, pr.target_branch
                                            ))
                                        };

                                        v_flex()
                                            .id(("pr-card", idx))
                                            .w_full()
                                            .p_3()
                                            .gap_1()
                                            .cursor_pointer()
                                            .rounded(theme.radius)
                                            .border_1()
                                            .border_color(if is_selected {
                                                theme.primary
                                            } else {
                                                theme.border
                                            })
                                            .bg(if is_selected {
                                                theme.primary.opacity(0.1)
                                            } else {
                                                theme.background
                                            })
                                            .hover(|s| {
                                                if is_selected {
                                                    s
                                                } else {
                                                    s.bg(theme.secondary.opacity(0.5))
                                                }
                                            })
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.select_pr(pr_click.clone(), true, window, cx);
                                            }))
                                            .child(
                                                h_flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_color(theme.primary)
                                                            .child(format!("PR #{}", pr.id)),
                                                    )
                                                    .when(!pr.repository_name.is_empty(), |row| {
                                                        row.child(
                                                            div()
                                                                .px_1p5()
                                                                .py_0p5()
                                                                .rounded(theme.radius)
                                                                .bg(theme.secondary)
                                                                .text_xs()
                                                                .text_color(theme.muted_foreground)
                                                                .child(pr.repository_name.clone()),
                                                        )
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme.foreground)
                                                    .child(pr.title),
                                            )
                                            .child(
                                                h_flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap_2()
                                                    .text_xs()
                                                    .text_color(theme.muted_foreground)
                                                    .child(format!("By {}", pr.author))
                                                    .when_some(branch_summary, |row, branches| {
                                                        row.child(div().truncate().child(branches))
                                                    }),
                                            )
                                    }))
                                    .into_any_element()
                            },
                        ),
                    )
                    .into_any_element()
            })
    }
}
