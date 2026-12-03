use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div, hsla,
    prelude::FluentBuilder as _, px,
};

use crate::features::settings::SettingsTab;
use crate::ui::components::{
    display_repo_name, render_context_pill, render_fetched_ticket_card, render_inline_error_box,
    render_inline_success_box,
};

use super::StoryElaboratorView;
use super::state::ElaboratorStage;

impl StoryElaboratorView {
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
        let worktree_enabled = settings.git_worktree_enabled;

        let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);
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
                                        .child("Configure Azure DevOps or GitHub and select Issues Tracker Source to search tickets and post plans."),
                                )
                                .child(
                                    Button::new("elab-open-connectors")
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
                                            Button::new("elab-fetch-ticket-preview")
                                                .ghost()
                                                .xsmall()
                                                .disabled(self.fetching_ticket)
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
                                    .child("Local Repository Path (Optional)"),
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
                                        Button::new("elab-browse-repo")
                                            .small()
                                            .icon(Icon::new(LucideIcon::FolderOpen).small())
                                            .label("Browse")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.browse_repo_dir(window, cx);
                                            })),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("If provided, Copilot can inspect codebase files (in an isolated Git worktree if enabled) to plan changes."),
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
                                        .child("The branch to checkout in the isolated worktree. Defaults to develop."),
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
                                    .child("Additional Context (Optional)"),
                            )
                            .child(Textarea::new(&self.additional_context_input).h(px(96.))),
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
                        col.child(render_inline_success_box(note, cx))
                    })
                    .child(
                        Button::new("elab-start")
                            .primary()
                            .w_full()
                            .disabled(self.selected_ticket_id.is_none())
                            .icon(Icon::new(LucideIcon::Rocket).small())
                            .label("Start Elaboration")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.handle_start_elaboration(window, cx);
                            })),
                    )
                    .when_some(self.fetched_ticket.clone(), |col, ticket| {
                        col.child(render_fetched_ticket_card(ticket, &theme))
                    }),
            )
            .into_any_element()
    }

    pub(super) fn render_context_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let worktree_enabled = self.app_state.read(cx).settings.git_worktree_enabled;
        let ticket_id = self
            .fetched_ticket
            .as_ref()
            .and_then(|t| t.id.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| self.active_ticket_id.clone())
            .or_else(|| self.selected_ticket_id.clone());
        let title_line = self
            .fetched_ticket
            .as_ref()
            .map(|t| t.title.clone())
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| match ticket_id.as_deref() {
                Some(id) if self.fetching_ticket => format!("Fetching ticket #{id}..."),
                Some(id) => format!("Ticket #{id}"),
                None => "Story Elaboration".to_string(),
            });
        let repo_raw = self.repo_path_input.read(cx).value().trim().to_string();
        let repo_name = display_repo_name(&repo_raw);
        let has_repo = !repo_raw.is_empty();
        let branch_display = {
            let raw = self.branch_input.read(cx).value().trim().to_string();
            if raw.is_empty() {
                "develop".to_string()
            } else {
                raw
            }
        };
        let additional_context = self
            .additional_context_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let is_running = self.stage == ElaboratorStage::Elaborating && self.is_generating;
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
                                    .child(if has_repo {
                                        render_context_pill(
                                            LucideIcon::Folder,
                                            repo_name,
                                            false,
                                            cx,
                                        )
                                        .into_any_element()
                                    } else {
                                        render_context_pill(
                                            LucideIcon::Ticket,
                                            "Ticket only",
                                            false,
                                            cx,
                                        )
                                        .into_any_element()
                                    })
                                    .when(has_repo && worktree_enabled, |row| {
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
                                Button::new("elab-toggle-context")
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
                            .when(is_running, |row| {
                                row.child(
                                    Button::new("elab-cancel")
                                        .danger()
                                        .small()
                                        .icon(Icon::new(LucideIcon::Square).small())
                                        .label("Cancel")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.stop_and_reset(true, window, cx);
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
                        .when(has_repo, |col| {
                            col.child(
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
                        })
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
}
