use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Textarea;
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, Theme, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px,
};

use crate::features::solution_designer::prompts::AreaDesignMode;
use crate::features::solution_designer::storage::{
    AreaStatus, DesignArea, GroundRulesStatus, LoadedProject, README_FILE_NAME,
};
use crate::ui::components::render_notice_banner;

use super::SolutionDesignerView;
use super::state::SelectedTarget;

impl SolutionDesignerView {
    pub(super) fn render_viewing_pane(
        &self,
        project: &LoadedProject,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match &self.selected_target {
            SelectedTarget::NewAreaForm => self.render_new_area_form(theme, cx),
            SelectedTarget::Readme => self.render_readme_view(project, theme, cx),
            SelectedTarget::Area(area_id) => {
                if let Some(area) = project.metadata.areas.iter().find(|a| a.id == *area_id) {
                    self.render_area_view(area, theme, cx)
                } else {
                    self.render_readme_view(project, theme, cx)
                }
            }
        }
    }

    fn render_readme_view(
        &self,
        project: &LoadedProject,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let project_clone = project.clone();
        let gr_status = project.metadata.effective_ground_rules_status();
        let first_planned_id = project
            .metadata
            .areas
            .iter()
            .find(|a| matches!(a.status, AreaStatus::Planned | AreaStatus::Active))
            .or_else(|| project.metadata.areas.first())
            .map(|a| a.id.clone());

        if gr_status == GroundRulesStatus::Pending && self.doc_markdown.trim().is_empty() {
            return v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .p_8()
                .gap_3()
                .child(Icon::new(LucideIcon::BookOpen).large().text_color(theme.primary))
                .child(
                    div()
                        .text_base()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Ground Rules Not Started"),
                )
                .child(
                    div()
                        .max_w(px(440.))
                        .text_center()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child("Run the Ground Rules interview to establish shared constraints and scaffold your project's design areas."),
                )
                .when_some(self.status_notice.clone(), |col, note| {
                    let view_for_notice = cx.entity();
                    col.child(
                        div().w_full().max_w(px(440.)).child(render_notice_banner(
                            "sd-ground-rules-dismiss-notice",
                            note,
                            move |_, cx| {
                                view_for_notice.update(cx, |this, cx| {
                                    this.status_notice = None;
                                    cx.notify();
                                });
                            },
                            cx,
                        )),
                    )
                })
                .child(
                    Button::new("sd-run-ground-rules")
                        .primary()
                        .icon(Icon::new(LucideIcon::Play).small())
                        .label("Start Ground Rules Interview")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.start_ground_rules_session(&project_clone, false, window, cx);
                        })),
                )
                .into_any_element();
        }

        let refine_non_empty = !self.refinement_input.read(cx).value().trim().is_empty();
        let has_doc = !self.doc_markdown.trim().is_empty();
        let is_active_gr = gr_status == GroundRulesStatus::Active;

        v_flex()
            .size_full()
            .bg(theme.background)
            .child(self.render_doc_header("Overview & Ground Rules", README_FILE_NAME, has_doc, theme, cx))
            .when(is_active_gr, |pane| {
                pane.child(self.render_active_draft_banner(
                    "Interview in progress — Ground Rules is paused as Active. Continue the interview to finish scoping and scaffold design areas.",
                    theme,
                ))
            })
            .child(self.render_doc_body(theme, cx))
            .when(self.is_refining, |pane| {
                pane.child(self.render_refinement_box(refine_non_empty, theme, cx))
            })
            .child(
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
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("sd-readme-reload")
                                    .ghost()
                                    .small()
                                    .icon(Icon::new(LucideIcon::RefreshCw).small())
                                    .label("Reload from Disk")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.reload_active_project_from_disk(window, cx);
                                    })),
                            )
                            .when(is_active_gr, |row| {
                                row.child(
                                    Button::new("sd-readme-mark-ready")
                                        .small()
                                        .icon(Icon::new(LucideIcon::CircleCheck).small())
                                        .label("Mark Ready")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.mark_ground_rules_ready(window, cx);
                                        })),
                                )
                            }),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .when(!self.is_refining, |row| {
                                row.child(
                                    Button::new("sd-readme-refine")
                                        .small()
                                        .icon(Icon::new(LucideIcon::Pencil).small())
                                        .label("Refine")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.is_refining = true;
                                            cx.notify();
                                        })),
                                )
                            })
                            .when(is_active_gr, |row| {
                                let project_for_resume = project_clone.clone();
                                row.child(
                                    Button::new("sd-resume-ground-rules")
                                        .primary()
                                        .small()
                                        .disabled(self.is_refining)
                                        .icon(Icon::new(LucideIcon::Play).small())
                                        .label("Continue Interview")
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.start_ground_rules_session(
                                                &project_for_resume,
                                                true,
                                                window,
                                                cx,
                                            );
                                        })),
                                )
                            })
                            .when(self.just_completed_ground_rules && !is_active_gr, |row| {
                                let target_id = first_planned_id.clone();
                                row.child(
                                    Button::new("sd-continue-to-areas")
                                        .primary()
                                        .small()
                                        .icon(Icon::new(LucideIcon::ArrowRight).small())
                                        .label("Continue to Project Areas")
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.just_completed_ground_rules = false;
                                            if let Some(id) = target_id.clone() {
                                                this.select_target(
                                                    SelectedTarget::Area(id),
                                                    window,
                                                    cx,
                                                );
                                            } else {
                                                this.select_target(
                                                    SelectedTarget::NewAreaForm,
                                                    window,
                                                    cx,
                                                );
                                            }
                                        })),
                                )
                            }),
                    ),
            )
            .into_any_element()
    }

    fn render_area_view(
        &self,
        area: &DesignArea,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let area_clone = area.clone();
        let area_id_for_toggle = area.id.clone();
        let has_doc = !self.doc_markdown.trim().is_empty();
        let refine_non_empty = !self.refinement_input.read(cx).value().trim().is_empty();

        if area.status == AreaStatus::Planned {
            let area_for_start = area.clone();
            return v_flex()
                .size_full()
                .bg(theme.background)
                .child(self.render_doc_header(&area.title, &area.file, has_doc, theme, cx))
                .child(self.render_doc_body(theme, cx))
                .child(
                    v_flex()
                        .gap_3()
                        .px_6()
                        .py_4()
                        .border_t_1()
                        .border_color(theme.border)
                        .bg(theme.sidebar)
                        .child(
                            v_flex()
                                .gap_1p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child("Additional Context for This Area (Optional)"),
                                )
                                .child(Textarea::new(&self.area_extra_context_input).h(px(76.))),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    Button::new("sd-planned-reload")
                                        .ghost()
                                        .small()
                                        .icon(Icon::new(LucideIcon::RefreshCw).small())
                                        .label("Reload from Disk")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.reload_active_project_from_disk(window, cx);
                                        })),
                                )
                                .child(
                                    Button::new("sd-start-area-design")
                                        .primary()
                                        .icon(Icon::new(LucideIcon::Rocket).small())
                                        .label("Start Design Session")
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.start_area_design_session(
                                                area_for_start.clone(),
                                                AreaDesignMode::Initial,
                                                window,
                                                cx,
                                            );
                                        })),
                                ),
                        ),
                )
                .into_any_element();
        }

        if area.status == AreaStatus::Active {
            let area_for_resume = area.clone();
            let area_id_for_mark = area.id.clone();
            return v_flex()
                .size_full()
                .bg(theme.background)
                .child(self.render_doc_header(&area.title, &area.file, has_doc, theme, cx))
                .child(self.render_active_draft_banner(
                    "Interview in progress — this design area is paused as Active. Continue the interview to resolve remaining topics.",
                    theme,
                ))
                .child(self.render_doc_body(theme, cx))
                .when(self.is_refining, |pane| {
                    pane.child(self.render_refinement_box(refine_non_empty, theme, cx))
                })
                .child(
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
                            h_flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    Button::new("sd-active-area-reload")
                                        .ghost()
                                        .small()
                                        .icon(Icon::new(LucideIcon::RefreshCw).small())
                                        .label("Reload from Disk")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.reload_active_project_from_disk(window, cx);
                                        })),
                                )
                                .child(
                                    Button::new("sd-active-area-mark-drafted")
                                        .small()
                                        .icon(Icon::new(LucideIcon::FileCheck).small())
                                        .label("Mark as Drafted")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.mark_area_drafted(&area_id_for_mark, cx);
                                        })),
                                ),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .when(!self.is_refining, |row| {
                                    row.child(
                                        Button::new("sd-active-area-refine")
                                            .small()
                                            .icon(Icon::new(LucideIcon::Pencil).small())
                                            .label("Refine")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.is_refining = true;
                                                cx.notify();
                                            })),
                                    )
                                })
                                .child(
                                    Button::new("sd-resume-area-design")
                                        .primary()
                                        .small()
                                        .disabled(self.is_refining)
                                        .icon(Icon::new(LucideIcon::Play).small())
                                        .label("Continue Interview")
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.start_area_design_session(
                                                area_for_resume.clone(),
                                                AreaDesignMode::ResumeActive,
                                                window,
                                                cx,
                                            );
                                        })),
                                ),
                        ),
                )
                .into_any_element();
        }

        let is_finalized = area.status == AreaStatus::Finalized;
        v_flex()
            .size_full()
            .bg(theme.background)
            .child(self.render_doc_header(&area.title, &area.file, has_doc, theme, cx))
            .child(self.render_doc_body(theme, cx))
            .when(self.is_refining, |pane| {
                pane.child(self.render_refinement_box(refine_non_empty, theme, cx))
            })
            .child(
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
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("sd-area-reload")
                                    .ghost()
                                    .small()
                                    .icon(Icon::new(LucideIcon::RefreshCw).small())
                                    .label("Reload from Disk")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.reload_active_project_from_disk(window, cx);
                                    })),
                            )
                            .child(
                                Button::new("sd-area-toggle-finalized")
                                    .small()
                                    .icon(
                                        Icon::new(if is_finalized {
                                            LucideIcon::RotateCcw
                                        } else {
                                            LucideIcon::CircleCheck
                                        })
                                        .small(),
                                    )
                                    .label(if is_finalized {
                                        "Reopen as Draft"
                                    } else {
                                        "Mark Finalized"
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.toggle_area_finalized(&area_id_for_toggle, cx);
                                    })),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("sd-area-redesign")
                                    .small()
                                    .disabled(self.is_refining)
                                    .icon(Icon::new(LucideIcon::MessagesSquare).small())
                                    .label("Re-design (Q&A)")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.start_area_design_session(
                                            area_clone.clone(),
                                            AreaDesignMode::Redesign,
                                            window,
                                            cx,
                                        );
                                    })),
                            )
                            .when(!self.is_refining, |row| {
                                row.child(
                                    Button::new("sd-area-refine")
                                        .primary()
                                        .small()
                                        .icon(Icon::new(LucideIcon::Pencil).small())
                                        .label("Refine")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.is_refining = true;
                                            cx.notify();
                                        })),
                                )
                            }),
                    ),
            )
            .into_any_element()
    }
}
