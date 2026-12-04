use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, Theme, h_flex, v_flex,
};
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, hsla, prelude::FluentBuilder as _, px,
};

use crate::features::solution_designer::storage::{
    AreaStatus, GroundRulesStatus, open_directory_in_os,
};
use crate::ui::components::{render_inline_error_box, render_notice_banner};

use super::SolutionDesignerView;
use super::state::{SelectedTarget, WorkspaceStage};

impl SolutionDesignerView {
    pub(super) fn render_workspace_screen(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(project) = self.active_project.as_ref() else {
            return self.render_landing_screen(cx);
        };

        let theme = cx.theme().clone();
        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);
        let indigo = hsla(243.0 / 360.0, 0.75, 0.59, 1.0);
        let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);

        let left_sidebar = v_flex()
            .size_full()
            .bg(theme.sidebar)
            .child(
                v_flex()
                    .p_3()
                    .gap_1p5()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        Button::new("sd-back-to-projects")
                            .ghost()
                            .small()
                            .icon(Icon::new(LucideIcon::Undo2).small())
                            .label("All Projects")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.return_to_landing(window, cx);
                            })),
                    )
                    .child(
                        div()
                            .px_2()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(project.metadata.name.clone()),
                    )
                    .child(
                        h_flex()
                            .px_2()
                            .items_center()
                            .flex_wrap()
                            .gap_1p5()
                            .child(
                                Button::new("sd-open-folder")
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(LucideIcon::FolderOpen).xsmall())
                                    .label("Open Folder")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(proj) = this.active_project.as_ref()
                                            && let Err(err) = open_directory_in_os(&proj.dir)
                                        {
                                            this.validation_error = Some(err.to_string());
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                Button::new("sd-reload-project")
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(LucideIcon::RefreshCw).xsmall())
                                    .label("Reload")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.reload_active_project_from_disk(window, cx);
                                    })),
                            )
                            .child({
                                let is_deleting_active = self
                                    .deleting_project_dir
                                    .as_ref()
                                    .is_some_and(|d| d == &project.dir);
                                Button::new("sd-delete-active-project")
                                    .ghost()
                                    .xsmall()
                                    .disabled(self.deleting_project_dir.is_some())
                                    .loading(is_deleting_active)
                                    .icon(Icon::new(LucideIcon::Trash).xsmall())
                                    .label("Delete")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        if let Some(proj) = this.active_project.clone() {
                                            this.open_delete_project_modal(proj, window, cx);
                                        }
                                    }))
                            }),
                    ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .p_3()
                    .gap_3()
                    .child({
                        let is_selected = self.selected_target == SelectedTarget::Readme;
                        let gr_status = project.metadata.effective_ground_rules_status();
                        let badge_col = match gr_status {
                            GroundRulesStatus::Pending => theme.muted_foreground,
                            GroundRulesStatus::Active => amber,
                            GroundRulesStatus::Completed => green,
                        };
                        let badge_lbl = gr_status.label();
                        h_flex()
                            .id("sd-nav-readme")
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .px_2p5()
                            .py_2()
                            .rounded(theme.radius)
                            .cursor_pointer()
                            .bg(if is_selected {
                                theme.secondary
                            } else {
                                theme.transparent
                            })
                            .hover(|s| s.bg(theme.secondary_hover))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.select_target(SelectedTarget::Readme, window, cx);
                            }))
                            .child(
                                h_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        Icon::new(LucideIcon::BookOpen)
                                            .small()
                                            .text_color(theme.primary),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .truncate()
                                            .child("Overview & Ground Rules"),
                                    ),
                            )
                            .child(
                                div()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded(px(4.))
                                    .bg(badge_col.opacity(0.12))
                                    .text_xs()
                                    .text_color(badge_col)
                                    .child(badge_lbl),
                            )
                    })
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .px_2()
                            .pt_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.muted_foreground)
                                    .child("DESIGN AREAS"),
                            )
                            .child(
                                Button::new("sd-new-area-btn")
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(LucideIcon::Plus).xsmall())
                                    .label("New Area")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.select_target(SelectedTarget::NewAreaForm, window, cx);
                                    })),
                            ),
                    )
                    .when(project.metadata.areas.is_empty(), |col| {
                        col.child(
                            div()
                                .px_2p5()
                                .py_2()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("No areas yet. Complete Ground Rules or click + New Area."),
                        )
                    })
                    .children(
                        project
                            .metadata
                            .areas
                            .iter()
                            .enumerate()
                            .map(|(idx, area)| {
                                let is_selected =
                                    self.selected_target == SelectedTarget::Area(area.id.clone());
                                let area_id = area.id.clone();
                                let (status_color, icon) = match area.status {
                                    AreaStatus::Planned => {
                                        (theme.muted_foreground, LucideIcon::FileText)
                                    }
                                    AreaStatus::Active => (amber, LucideIcon::Clock),
                                    AreaStatus::Drafted => (indigo, LucideIcon::FileCheck),
                                    AreaStatus::Finalized => (green, LucideIcon::CircleCheck),
                                };
                                h_flex()
                                    .id(("sd-area-nav", idx))
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .px_2p5()
                                    .py_2()
                                    .rounded(theme.radius)
                                    .cursor_pointer()
                                    .bg(if is_selected {
                                        theme.secondary
                                    } else {
                                        theme.transparent
                                    })
                                    .hover(|s| s.bg(theme.secondary_hover))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.select_target(
                                            SelectedTarget::Area(area_id.clone()),
                                            window,
                                            cx,
                                        );
                                    }))
                                    .child(
                                        h_flex()
                                            .flex_1()
                                            .min_w_0()
                                            .items_center()
                                            .gap_2()
                                            .child(Icon::new(icon).small().text_color(status_color))
                                            .child(
                                                v_flex()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .truncate()
                                                            .child(area.title.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_family(
                                                                theme.mono_font_family.clone(),
                                                            )
                                                            .text_color(theme.muted_foreground)
                                                            .truncate()
                                                            .child(area.file.clone()),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded(px(4.))
                                            .bg(status_color.opacity(0.12))
                                            .text_xs()
                                            .text_color(status_color)
                                            .child(area.status.label()),
                                    )
                            }),
                    ),
            )
            .child(
                v_flex()
                    .p_3()
                    .gap_1p5()
                    .border_t_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.muted_foreground)
                            .child("Copilot Model"),
                    )
                    .child(self.model_dropdown.clone()),
            );

        let right_content: AnyElement = match self.stage {
            WorkspaceStage::Interviewing => self.render_interview_pane(&theme, cx),
            WorkspaceStage::Viewing => self.render_viewing_pane(project, &theme, cx),
        };

        h_resizable("solution-designer-workspace-split")
            .child(
                resizable_panel()
                    .size(px(300.))
                    .size_range(px(250.)..px(440.))
                    .child(left_sidebar),
            )
            .child(resizable_panel().child(right_content))
            .into_any_element()
    }

    pub(super) fn render_new_area_form(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let can_start = !self.new_area_title_input.read(cx).value().trim().is_empty();

        v_flex()
            .size_full()
            .bg(theme.background)
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .px_6()
                    .py_3()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(Icon::new(LucideIcon::FilePlus).small().text_color(theme.primary))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("New Design Area"),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .p_6()
                    .child(
                        v_flex()
                            .max_w(px(640.))
                            .p_5()
                            .gap_4()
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
                                            .child("Area Title"),
                                    )
                                    .child(Input::new(&self.new_area_title_input)),
                            )
                            .child(
                                v_flex()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("Working Context (Optional)"),
                                    )
                                    .child(Textarea::new(&self.new_area_context_input).h(px(140.)))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child("Copilot will read README.md and sibling docs, interview you with /grill-me questions, then write the new area document."),
                                    ),
                            )
                            .when_some(self.status_notice.clone(), |col, note| {
                                let view_for_notice = cx.entity();
                                col.child(render_notice_banner(
                                    "sd-new-area-dismiss-notice",
                                    note,
                                    move |_, cx| {
                                        view_for_notice.update(cx, |this, cx| {
                                            this.status_notice = None;
                                            cx.notify();
                                        });
                                    },
                                    cx,
                                ))
                            })
                            .when_some(self.validation_error.clone(), |col, err| {
                                col.child(render_inline_error_box(err, cx))
                            })
                            .child(
                                h_flex().justify_end().child(
                                    Button::new("sd-start-new-area")
                                        .primary()
                                        .disabled(!can_start)
                                        .icon(Icon::new(LucideIcon::Rocket).small())
                                        .label("Start Area Design Session")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.start_new_area_session(window, cx);
                                        })),
                                ),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn render_active_draft_banner(
        &self,
        message: &'static str,
        theme: &Theme,
    ) -> AnyElement {
        let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);
        h_flex()
            .items_center()
            .gap_2()
            .mx_6()
            .mt_4()
            .px_4()
            .py_2p5()
            .rounded(theme.radius)
            .border_1()
            .border_color(amber.opacity(0.45))
            .bg(amber.opacity(0.1))
            .text_xs()
            .text_color(amber)
            .child(Icon::new(LucideIcon::Clock).small())
            .child(div().flex_1().child(message))
            .into_any_element()
    }
}
