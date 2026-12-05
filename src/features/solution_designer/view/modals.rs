use std::cell::Cell;

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, Size, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::{
    Context, Focusable as _, FontWeight, ParentElement as _, Styled as _, Window, div, hsla,
    prelude::FluentBuilder as _, px,
};

use crate::features::solution_designer::storage::{LoadedProject, os_trash_name};
use crate::ui::components::render_inline_error_box;

use super::SolutionDesignerView;
use super::state::{LeaveInterviewCallback, WorkspaceStage};

impl SolutionDesignerView {
    pub(super) fn open_create_project_modal(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.validation_error = None;
        let view = cx.entity();
        let initial_focus = Cell::new(true);

        window.open_dialog(cx, move |dialog, window, cx| {
            let (project_name_input, initial_context_input, model_dropdown, validation_error) = {
                let state = view.read(cx);
                (
                    state.project_name_input.clone(),
                    state.initial_context_input.clone(),
                    state.model_dropdown.clone(),
                    state.validation_error.clone(),
                )
            };

            if initial_focus.replace(false) {
                project_name_input.focus_handle(cx).focus(window, cx);
            }

            let theme = cx.theme().clone();
            let can_start = !project_name_input.read(cx).value().trim().is_empty();
            let view_for_submit = view.clone();

            dialog
                .w(px(540.))
                .overlay_closable(true)
                .close_button(true)
                .title(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Icon::new(LucideIcon::Rocket)
                                .with_size(Size::Medium)
                                .text_color(theme.primary),
                        )
                        .child("Start a New Project"),
                )
                .child(
                    v_flex()
                        .gap_4()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("Create a project folder and run a Ground Rules interview to define scope, constraints, and design areas."),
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
                                .child(Input::new(&project_name_input)),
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
                                .child(Textarea::new(&initial_context_input).h(px(160.)))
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
                                .child(model_dropdown),
                        )
                        .when_some(validation_error, |col, err| {
                            col.child(render_inline_error_box(err, cx))
                        }),
                )
                .footer(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("sd-create-project-cancel")
                                .ghost()
                                .label("Cancel")
                                .on_click(|_, window, cx| {
                                    window.close_dialog(cx);
                                }),
                        )
                        .child(
                            Button::new("sd-start-ground-rules")
                                .primary()
                                .disabled(!can_start)
                                .icon(Icon::new(LucideIcon::Rocket).small())
                                .label("Start Ground Rules")
                                .on_click(move |_, window, cx| {
                                    let created = view_for_submit
                                        .update(cx, |this, cx| this.handle_create_project(window, cx));
                                    if created {
                                        window.close_dialog(cx);
                                    }
                                }),
                        ),
                )
        });
    }

    pub(super) fn open_leave_interview_modal(
        &mut self,
        discard_label: &'static str,
        detail: String,
        window: &mut Window,
        cx: &mut Context<Self>,
        on_discard: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let view = cx.entity();
        let is_running = self.is_generating;
        let can_save_pause = self.is_waiting_for_user && !self.is_generating;
        let on_discard: LeaveInterviewCallback = std::rc::Rc::new(on_discard);

        window.open_dialog(cx, move |dialog, _window, cx| {
            let theme = cx.theme();
            let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);
            let title_text = if is_running {
                "Cancel Active Turn & Leave?"
            } else {
                "Leave Design Interview?"
            };
            let view_for_save = view.clone();
            let view_for_discard = view.clone();
            let discard_cb = on_discard.clone();

            dialog
                .w(px(480.))
                .overlay_closable(true)
                .close_button(true)
                .title(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Icon::new(LucideIcon::TriangleAlert)
                                .with_size(Size::Medium)
                                .text_color(amber),
                        )
                        .child(title_text),
                )
                .child(
                    v_flex().gap_2().child(
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(detail.clone()),
                    ),
                )
                .footer(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("sd-leave-keep")
                                .ghost()
                                .label("Keep Working")
                                .on_click(|_, window, cx| {
                                    window.close_dialog(cx);
                                }),
                        )
                        .when(can_save_pause, |row| {
                            row.child(
                                Button::new("sd-leave-save-pause")
                                    .primary()
                                    .icon(Icon::new(LucideIcon::Save).small())
                                    .label("Save & Pause")
                                    .on_click(move |_, window, cx| {
                                        window.close_dialog(cx);
                                        view_for_save.update(cx, |this, cx| {
                                            this.pause_and_save_session(window, cx);
                                        });
                                    }),
                            )
                        })
                        .child(
                            Button::new("sd-leave-discard")
                                .danger()
                                .icon(Icon::new(LucideIcon::Trash).small())
                                .label(discard_label)
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    view_for_discard.update(cx, |this, cx| {
                                        discard_cb(this, window, cx);
                                    });
                                }),
                        ),
                )
        });
    }

    pub(super) fn open_delete_project_modal(
        &mut self,
        project: LoadedProject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.deleting_project_dir.is_some() {
            return;
        }
        let view = cx.entity();
        let trash_name = os_trash_name();
        let project_name = project.metadata.name.clone();
        let project_dir_str = project.dir.display().to_string();
        let has_active_session = self
            .active_project
            .as_ref()
            .is_some_and(|p| p.dir == project.dir)
            && (self.stage == WorkspaceStage::Interviewing || self.active_session.is_some());

        window.open_dialog(cx, move |dialog, _window, cx| {
            let theme = cx.theme();
            let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);
            let view_for_confirm = view.clone();
            let project_for_confirm = project.clone();

            dialog
                .w(px(480.))
                .overlay_closable(true)
                .close_button(true)
                .title(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Icon::new(LucideIcon::TriangleAlert)
                                .with_size(Size::Medium)
                                .text_color(amber),
                        )
                        .child("Delete Project?"),
                )
                .child(
                    v_flex()
                        .gap_3()
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.muted_foreground)
                                .child(format!(
                                    "Project \"{project_name}\" and all its design documents will be moved to the {trash_name}."
                                )),
                        )
                        .child(
                            div()
                                .px_3()
                                .py_2()
                                .rounded(theme.radius)
                                .border_1()
                                .border_color(theme.border)
                                .bg(theme.sidebar)
                                .text_xs()
                                .font_family(theme.mono_font_family.clone())
                                .text_color(theme.foreground)
                                .child(project_dir_str.clone()),
                        )
                        .when(has_active_session, |col| {
                            col.child(
                                h_flex()
                                    .p_2p5()
                                    .gap_2()
                                    .items_start()
                                    .rounded(theme.radius)
                                    .border_1()
                                    .border_color(amber.opacity(0.4))
                                    .bg(amber.opacity(0.08))
                                    .text_xs()
                                    .text_color(amber)
                                    .child(Icon::new(LucideIcon::TriangleAlert).small().flex_shrink_0())
                                    .child(div().flex_1().child(
                                        "The active Copilot design session for this project will be cancelled and stopped.",
                                    )),
                            )
                        })
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(format!(
                                    "You can restore this folder from the {trash_name} if needed."
                                )),
                        ),
                )
                .footer(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("sd-delete-project-cancel")
                                .ghost()
                                .label("Cancel")
                                .on_click(|_, window, cx| {
                                    window.close_dialog(cx);
                                }),
                        )
                        .child(
                            Button::new("sd-delete-project-confirm")
                                .danger()
                                .icon(Icon::new(LucideIcon::Trash).small())
                                .label(format!("Move to {trash_name}"))
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    view_for_confirm.update(cx, |this, cx| {
                                        this.execute_delete_project(
                                            project_for_confirm.clone(),
                                            false,
                                            window,
                                            cx,
                                        );
                                    });
                                }),
                        ),
                )
        });
    }

    pub(super) fn open_permanent_delete_confirm_modal(
        &mut self,
        project: LoadedProject,
        reason: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.entity();
        let trash_name = os_trash_name();
        let project_name = project.metadata.name.clone();
        let project_dir_str = project.dir.display().to_string();

        window.open_dialog(cx, move |dialog, _window, cx| {
            let theme = cx.theme();
            let red = hsla(0.0, 0.78, 0.55, 1.0);
            let view_for_confirm = view.clone();
            let project_for_confirm = project.clone();

            dialog
                .w(px(480.))
                .overlay_closable(true)
                .close_button(true)
                .title(
                    h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Icon::new(LucideIcon::TriangleAlert)
                                .with_size(Size::Medium)
                                .text_color(red),
                        )
                        .child(format!("Couldn't Move to {trash_name}")),
                )
                .child(
                    v_flex()
                        .gap_3()
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.muted_foreground)
                                .child(format!(
                                    "Moving \"{project_name}\" to the {trash_name} failed: {reason}"
                                )),
                        )
                        .child(
                            div()
                                .px_3()
                                .py_2()
                                .rounded(theme.radius)
                                .border_1()
                                .border_color(theme.border)
                                .bg(theme.sidebar)
                                .text_xs()
                                .font_family(theme.mono_font_family.clone())
                                .text_color(theme.foreground)
                                .child(project_dir_str.clone()),
                        )
                        .child(
                            h_flex()
                                .p_2p5()
                                .gap_2()
                                .items_start()
                                .rounded(theme.radius)
                                .border_1()
                                .border_color(red.opacity(0.4))
                                .bg(red.opacity(0.08))
                                .text_xs()
                                .text_color(red)
                                .child(Icon::new(LucideIcon::CircleAlert).small().flex_shrink_0())
                                .child(div().flex_1().child(
                                    "Permanently delete this project directory instead? All files inside it will be removed immediately and cannot be recovered.",
                                )),
                        ),
                )
                .footer(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("sd-perm-delete-cancel")
                                .ghost()
                                .label("Cancel")
                                .on_click(|_, window, cx| {
                                    window.close_dialog(cx);
                                }),
                        )
                        .child(
                            Button::new("sd-perm-delete-confirm")
                                .danger()
                                .icon(Icon::new(LucideIcon::Trash).small())
                                .label("Permanently Delete")
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    view_for_confirm.update(cx, |this, cx| {
                                        this.execute_delete_project(
                                            project_for_confirm.clone(),
                                            true,
                                            window,
                                            cx,
                                        );
                                    });
                                }),
                        ),
                )
        });
    }
}
