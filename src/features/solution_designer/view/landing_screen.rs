use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, Theme, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, hsla, prelude::FluentBuilder as _, px,
};

use crate::features::settings::SettingsTab;
use crate::features::solution_designer::storage::{AreaStatus, GroundRulesStatus, LoadedProject};
use crate::ui::components::render_inline_error_box;

use super::SolutionDesignerView;
use super::state::format_rfc3339_short;

impl SolutionDesignerView {
    fn render_unconfigured_banner(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let app_state = self.app_state.clone();

        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .p_8()
            .child(
                v_flex()
                    .max_w(px(520.))
                    .p_6()
                    .gap_4()
                    .rounded(theme.radius_lg)
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.sidebar)
                    .items_center()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(52.))
                            .rounded(theme.radius_lg)
                            .bg(theme.secondary)
                            .text_color(theme.primary)
                            .child(Icon::new(LucideIcon::Layers).large()),
                    )
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Set a Solution Design Directory"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_center()
                            .text_color(theme.muted_foreground)
                            .child("Choose a base folder on disk where your solution design projects, Markdown documents, and .stitch.json metadata will live."),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .pt_1()
                            .child(
                                Button::new("sd-setup-browse")
                                    .primary()
                                    .icon(Icon::new(LucideIcon::FolderOpen).small())
                                    .label("Choose Directory...")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.browse_base_dir(window, cx);
                                    })),
                            )
                            .child(
                                Button::new("sd-setup-settings")
                                    .ghost()
                                    .icon(Icon::new(LucideIcon::Settings).small())
                                    .label("Open Settings")
                                    .on_click(move |_, _, cx| {
                                        app_state.update(cx, |state, cx| {
                                            state.navigate_to_settings_tab(SettingsTab::General, cx);
                                            cx.notify();
                                        });
                                    }),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn render_landing_screen(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(base_dir) = self
            .app_state
            .read(cx)
            .settings
            .solution_design_base_dir
            .clone()
        else {
            return self.render_unconfigured_banner(cx);
        };

        let theme = cx.theme().clone();
        let red = hsla(0.0, 0.78, 0.55, 1.0);
        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);
        let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);
        let can_start = !self.project_name_input.read(cx).value().trim().is_empty();

        let left_pane = v_flex()
            .size_full()
            .overflow_y_scrollbar()
            .bg(theme.sidebar)
            .p_5()
            .gap_4()
            .child(
                v_flex()
                    .gap_0p5()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Start a New Project"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Create a project folder and run a Ground Rules interview to define scope, constraints, and design areas."),
                    ),
            )
            .child(
                v_flex()
                    .gap_1p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Project Name"),
                    )
                    .child(Input::new(&self.project_name_input)),
            )
            .child(
                v_flex()
                    .gap_1p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Initial Working Context"),
                    )
                    .child(Textarea::new(&self.initial_context_input).h(px(180.)))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Share what you're building, key constraints, non-goals, or rough architectural thoughts."),
                    ),
            )
            .child(
                v_flex()
                    .gap_1p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Copilot Model"),
                    )
                    .child(self.model_dropdown.clone()),
            )
            .when_some(self.validation_error.clone(), |col, err| {
                col.child(render_inline_error_box(err, cx))
            })
            .child(
                div().pt_1().child(
                    Button::new("sd-start-ground-rules")
                        .primary()
                        .w_full()
                        .disabled(!can_start)
                        .icon(Icon::new(LucideIcon::Rocket).small())
                        .label("Start Ground Rules")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.handle_create_project(window, cx);
                        })),
                ),
            );

        let base_dir_str = base_dir.to_string_lossy().to_string();
        let right_pane = v_flex()
            .size_full()
            .bg(theme.background)
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .px_6()
                    .py_3p5()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Continue Existing Project"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_family(theme.mono_font_family.clone())
                                    .text_color(theme.muted_foreground)
                                    .truncate()
                                    .child(base_dir_str),
                            ),
                    )
                    .child(
                        Button::new("sd-refresh-projects")
                            .ghost()
                            .small()
                            .disabled(self.projects_loading)
                            .loading(self.projects_loading)
                            .icon(Icon::new(LucideIcon::RefreshCw).small())
                            .label("Refresh")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.refresh_projects(window, cx);
                            })),
                    ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scrollbar()
                    .p_6()
                    .gap_3()
                    .when_some(self.status_notice.clone(), |col, msg| {
                        col.child(
                            h_flex()
                                .w_full()
                                .px_3()
                                .py_2()
                                .gap_2()
                                .items_center()
                                .rounded(theme.radius)
                                .border_1()
                                .border_color(green.opacity(0.35))
                                .bg(green.opacity(0.08))
                                .text_xs()
                                .text_color(green)
                                .child(Icon::new(LucideIcon::CircleCheck).small().flex_shrink_0())
                                .child(div().flex_1().min_w_0().child(msg))
                                .child(
                                    Button::new("sd-dismiss-landing-notice")
                                        .ghost()
                                        .xsmall()
                                        .icon(Icon::new(LucideIcon::X).xsmall())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.status_notice = None;
                                            cx.notify();
                                        })),
                                ),
                        )
                    })
                    .when_some(self.delete_error.clone(), |col, err| {
                        col.child(
                            h_flex()
                                .w_full()
                                .px_3()
                                .py_2()
                                .gap_2()
                                .items_center()
                                .rounded(theme.radius)
                                .border_1()
                                .border_color(red.opacity(0.4))
                                .bg(red.opacity(0.08))
                                .text_xs()
                                .text_color(red)
                                .child(Icon::new(LucideIcon::CircleAlert).small().flex_shrink_0())
                                .child(div().flex_1().min_w_0().child(err))
                                .child(
                                    Button::new("sd-dismiss-delete-error")
                                        .ghost()
                                        .xsmall()
                                        .icon(Icon::new(LucideIcon::X).xsmall())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.delete_error = None;
                                            cx.notify();
                                        })),
                                ),
                        )
                    })
                    .child(self.render_projects_list(&theme, green, amber, red, cx)),
            );

        h_resizable("solution-designer-landing-split")
            .child(
                resizable_panel()
                    .size(px(390.))
                    .size_range(px(320.)..px(540.))
                    .child(left_pane),
            )
            .child(resizable_panel().child(right_pane))
            .into_any_element()
    }

    fn render_projects_list(
        &self,
        theme: &Theme,
        green: Hsla,
        amber: Hsla,
        red: Hsla,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.projects_loading {
            return v_flex()
                .py_12()
                .items_center()
                .justify_center()
                .gap_3()
                .child(Spinner::new().large().color(theme.primary))
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child("Scanning solution design projects..."),
                )
                .into_any_element();
        }

        if let Some(err) = &self.projects_error {
            return h_flex()
                .p_4()
                .gap_2()
                .rounded(theme.radius)
                .border_1()
                .border_color(red.opacity(0.4))
                .bg(red.opacity(0.08))
                .text_xs()
                .text_color(red)
                .child(Icon::new(LucideIcon::CircleAlert).small())
                .child(div().flex_1().child(err.clone()))
                .into_any_element();
        }

        if self.projects.is_empty() {
            return v_flex()
                .py_12()
                .items_center()
                .justify_center()
                .gap_2()
                .child(Icon::new(LucideIcon::Folder).large().text_color(theme.muted_foreground))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("No Solution Design Projects Yet"),
                )
                .child(
                    div()
                        .max_w(px(380.))
                        .text_center()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("Create your first project on the left to kick off a Ground Rules interview."),
                )
                .into_any_element();
        }

        let mut cards = Vec::with_capacity(self.projects.len());
        for (idx, project) in self.projects.iter().enumerate() {
            cards.push(self.render_project_card(idx, project, theme, green, amber, cx));
        }

        v_flex()
            .gap_3()
            .children(cards)
            .into_any_element()
    }

    fn render_project_card(
        &self,
        idx: usize,
        project: &LoadedProject,
        theme: &Theme,
        green: Hsla,
        amber: Hsla,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let total = project.metadata.areas.len();
        let active = project
            .metadata
            .areas
            .iter()
            .filter(|a| a.status == AreaStatus::Active)
            .count();
        let drafted = project
            .metadata
            .areas
            .iter()
            .filter(|a| matches!(a.status, AreaStatus::Drafted | AreaStatus::Finalized))
            .count();
        let finalized = project
            .metadata
            .areas
            .iter()
            .filter(|a| a.status == AreaStatus::Finalized)
            .count();

        let gr_status = project.metadata.effective_ground_rules_status();
        let progress_label = match gr_status {
            GroundRulesStatus::Pending => "Ground Rules Pending".to_string(),
            GroundRulesStatus::Active => "Ground Rules Active".to_string(),
            GroundRulesStatus::Completed => {
                if total == 0 {
                    "Ground Rules Complete".to_string()
                } else {
                    let mut parts = vec![format!("{drafted}/{total} drafted")];
                    if active > 0 {
                        parts.push(format!("{active} active"));
                    }
                    if finalized > 0 {
                        parts.push(format!("{finalized} finalized"));
                    }
                    parts.join(" • ")
                }
            }
        };

        let badge_color = match gr_status {
            GroundRulesStatus::Pending => theme.muted_foreground,
            GroundRulesStatus::Active => amber,
            GroundRulesStatus::Completed => {
                if total > 0 && finalized == total {
                    green
                } else if active > 0 && drafted == 0 {
                    amber
                } else {
                    theme.primary
                }
            }
        };

        let updated_label = format_rfc3339_short(&project.metadata.updated_at);
        let proj_for_open = project.clone();
        let proj_for_delete = project.clone();
        let is_deleting_this = self
            .deleting_project_dir
            .as_ref()
            .is_some_and(|d| d == &project.dir);
        let any_deleting = self.deleting_project_dir.is_some();

        h_flex()
            .w_full()
            .p_3()
            .items_center()
            .justify_between()
            .gap_2()
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .hover(|s| s.bg(theme.secondary_hover))
            .child(
                h_flex()
                    .id(("sd-project-card", idx))
                    .flex_1()
                    .min_w_0()
                    .p_1()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if this
                            .deleting_project_dir
                            .as_ref()
                            .is_some_and(|d| d == &proj_for_open.dir)
                        {
                            return;
                        }
                        this.open_project(proj_for_open.clone(), window, cx);
                    }))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        Icon::new(LucideIcon::Folder)
                                            .small()
                                            .text_color(theme.primary),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .truncate()
                                            .child(project.metadata.name.clone()),
                                    ),
                            )
                            .when_some(project.metadata.list_summary(), |col, summary| {
                                col.child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .truncate()
                                        .child(summary),
                                )
                            }),
                    )
                    .child(
                        v_flex()
                            .items_end()
                            .gap_1()
                            .flex_shrink_0()
                            .child(
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded(theme.radius)
                                    .border_1()
                                    .border_color(badge_color.opacity(0.4))
                                    .bg(badge_color.opacity(0.1))
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(badge_color)
                                    .child(progress_label),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_1()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(Icon::new(LucideIcon::Clock).xsmall())
                                    .child(updated_label),
                            ),
                    ),
            )
            .child(
                div()
                    .id(("sd-project-delete-wrap", idx))
                    .flex_shrink_0()
                    .tooltip(|window, cx| Tooltip::new("Delete project").build(window, cx))
                    .child(
                        Button::new(("sd-project-delete", idx))
                            .ghost()
                            .small()
                            .disabled(any_deleting)
                            .loading(is_deleting_this)
                            .icon(Icon::new(LucideIcon::Trash).small())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_delete_project_modal(
                                    proj_for_delete.clone(),
                                    window,
                                    cx,
                                );
                            })),
                    ),
            )
            .into_any_element()
    }
}
