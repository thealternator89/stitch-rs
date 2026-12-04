use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{
    Copy as EditorCopy, Cut as EditorCut, Editor, Paste as EditorPaste,
    SelectAll as EditorSelectAll, Textarea,
};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, Theme, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, hsla, prelude::FluentBuilder as _, px,
    relative,
};

use crate::ui::components::{MarkdownView, render_active_error_banner, render_notice_banner};

use super::state::{AutosaveState, DocViewMode, line_selection_from_rope};
use super::{AttachSelectionToRefine, SolutionDesignerView};

impl SolutionDesignerView {
    pub(super) fn render_autosave_badge(
        &self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);
        let red = hsla(0.0, 0.78, 0.55, 1.0);

        match self.autosave_state {
            AutosaveState::Idle => {
                if self.doc_view_mode != DocViewMode::Code {
                    return None;
                }
                Some(
                    h_flex()
                        .items_center()
                        .gap_1()
                        .px_2()
                        .py_0p5()
                        .rounded(theme.radius)
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.secondary)
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.muted_foreground)
                        .child(Icon::new(LucideIcon::Check).xsmall())
                        .child("Saved")
                        .into_any_element(),
                )
            }
            AutosaveState::Saving => Some(
                h_flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .py_0p5()
                    .rounded(theme.radius)
                    .border_1()
                    .border_color(theme.primary.opacity(0.4))
                    .bg(theme.primary.opacity(0.1))
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.primary)
                    .child(Spinner::new().xsmall().color(theme.primary))
                    .child("Saving...")
                    .into_any_element(),
            ),
            AutosaveState::Saved => Some(
                h_flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .py_0p5()
                    .rounded(theme.radius)
                    .border_1()
                    .border_color(green.opacity(0.4))
                    .bg(green.opacity(0.1))
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(green)
                    .child(Icon::new(LucideIcon::Check).xsmall())
                    .child("Saved")
                    .into_any_element(),
            ),
            AutosaveState::Error => Some(
                h_flex()
                    .id("sd-autosave-retry")
                    .items_center()
                    .gap_1()
                    .px_2()
                    .py_0p5()
                    .rounded(theme.radius)
                    .border_1()
                    .border_color(red.opacity(0.45))
                    .bg(red.opacity(0.1))
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(red)
                    .cursor_pointer()
                    .hover(|s| s.bg(red.opacity(0.16)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let _ = this.flush_pending_autosave(cx);
                    }))
                    .child(Icon::new(LucideIcon::CircleAlert).xsmall())
                    .child("Save failed — Retry")
                    .into_any_element(),
            ),
        }
    }

    pub(super) fn render_doc_header(
        &self,
        title: &str,
        file: &str,
        has_doc: bool,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let autosave_badge = self.render_autosave_badge(theme, cx);
        let copied = self.copy_feedback.is_copied();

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
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_2()
                    .child(
                        Icon::new(LucideIcon::FileText)
                            .small()
                            .text_color(theme.primary),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(title.to_string()),
                    )
                    .child(
                        div()
                            .px_2()
                            .py_0p5()
                            .rounded(px(4.))
                            .bg(theme.secondary)
                            .font_family(theme.mono_font_family.clone())
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(file.to_string()),
                    ),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .flex_shrink_0()
                    .when_some(autosave_badge, |row, badge| row.child(badge))
                    .child(
                        h_flex()
                            .items_center()
                            .p_0p5()
                            .gap_0p5()
                            .rounded(theme.radius)
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.background)
                            .child({
                                let btn = Button::new("sd-doc-mode-rendered")
                                    .xsmall()
                                    .icon(Icon::new(LucideIcon::Eye).xsmall())
                                    .label("Rendered")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.set_doc_view_mode(DocViewMode::Rendered, window, cx);
                                    }));
                                if self.doc_view_mode == DocViewMode::Rendered {
                                    btn.primary()
                                } else {
                                    btn.ghost()
                                }
                            })
                            .child({
                                let btn = Button::new("sd-doc-mode-code")
                                    .xsmall()
                                    .icon(Icon::new(LucideIcon::FileCode).xsmall())
                                    .label("Code")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.set_doc_view_mode(DocViewMode::Code, window, cx);
                                    }));
                                if self.doc_view_mode == DocViewMode::Code {
                                    btn.primary()
                                } else {
                                    btn.ghost()
                                }
                            }),
                    )
                    .when(has_doc, |row| {
                        row.child(
                            Button::new("sd-copy-doc")
                                .small()
                                .icon(
                                    Icon::new(if copied {
                                        LucideIcon::Check
                                    } else {
                                        LucideIcon::Copy
                                    })
                                    .small(),
                                )
                                .label(if copied { "Copied!" } else { "Copy" })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.copy_doc(cx);
                                })),
                        )
                    }),
            )
    }

    pub(super) fn render_doc_body(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let red = hsla(0.0, 0.78, 0.55, 1.0);
        let view_for_dismiss = cx.entity();
        let view_for_notice = cx.entity();

        if self.doc_view_mode == DocViewMode::Code {
            let can_refine = self.can_refine_selected_target();
            let current_selection = can_refine.then_some(self.editor_selection_lines).flatten();
            let doc_editor_for_menu = self.doc_editor.clone();

            return v_flex()
                .flex_1()
                .min_h_0()
                .w_full()
                .p_6()
                .gap_4()
                .when_some(self.status_notice.clone(), |col, note| {
                    col.child(render_notice_banner(
                        "sd-view-dismiss-notice",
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
                    col.child(render_active_error_banner(
                        "sd-dismiss-view-error",
                        err,
                        move |_, cx| {
                            view_for_dismiss.update(cx, |this, cx| {
                                this.validation_error = None;
                                cx.notify();
                            });
                        },
                        cx,
                    ))
                })
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .on_action(
                            cx.listener(|this, _: &AttachSelectionToRefine, window, cx| {
                                this.attach_editor_selection_to_refine(window, cx);
                            }),
                        )
                        .child(
                            Editor::new(&self.doc_editor)
                                .h(relative(1.0))
                                .w_full()
                                .context_menu(move |mut menu, _window, cx| {
                                    let ed = doc_editor_for_menu.read(cx);
                                    let sel =
                                        line_selection_from_rope(ed.text(), ed.selected_range());
                                    let has_sel = !ed.selected_range().is_empty();
                                    let editable = ed.is_editable();

                                    if can_refine && let Some(sel) = sel {
                                        menu = menu
                                            .menu_with_icon(
                                                format!("Attach {} to Refine", sel.label()),
                                                Icon::new(LucideIcon::Paperclip).xsmall(),
                                                Box::new(AttachSelectionToRefine),
                                            )
                                            .separator();
                                    }

                                    menu.menu_with_disabled(
                                        "Cut",
                                        !(editable && has_sel),
                                        Box::new(EditorCut),
                                    )
                                    .menu_with_disabled("Copy", !has_sel, Box::new(EditorCopy))
                                    .menu_with_disabled("Paste", !editable, Box::new(EditorPaste))
                                    .separator()
                                    .menu("Select All", Box::new(EditorSelectAll))
                                }),
                        )
                        .when_some(current_selection, |container, sel| {
                            let already_attached = self.attached_refine_lines == Some(sel);
                            let btn = Button::new("sd-attach-selection-refine").small();
                            let btn = if already_attached {
                                btn.icon(Icon::new(LucideIcon::Check).xsmall())
                                    .label(format!("Attached ({})", sel.label()))
                            } else {
                                btn.primary()
                                    .icon(Icon::new(LucideIcon::Paperclip).xsmall())
                                    .label(format!("Attach {} to Refine", sel.label()))
                            };
                            container.child(
                                div()
                                    .absolute()
                                    .bottom_3()
                                    .right_4()
                                    .shadow_md()
                                    .rounded(theme.radius)
                                    .child(btn.on_click(cx.listener(|this, _, window, cx| {
                                        this.attach_editor_selection_to_refine(window, cx);
                                    }))),
                            )
                        }),
                )
                .into_any_element();
        }

        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scrollbar()
            .p_6()
            .child(
                v_flex()
                    .gap_4()
                    .when_some(self.status_notice.clone(), |col, note| {
                        col.child(render_notice_banner(
                            "sd-view-dismiss-notice",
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
                        col.child(render_active_error_banner(
                            "sd-dismiss-view-error",
                            err,
                            move |_, cx| {
                                view_for_dismiss.update(cx, |this, cx| {
                                    this.validation_error = None;
                                    cx.notify();
                                });
                            },
                            cx,
                        ))
                    })
                    .child(if !self.doc_markdown.trim().is_empty() {
                        div()
                            .p_5()
                            .rounded(theme.radius_lg)
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.sidebar)
                            .child(
                                MarkdownView::new(
                                    ("sd-doc", self.doc_version),
                                    self.doc_markdown.clone(),
                                )
                                .selectable(true),
                            )
                            .into_any_element()
                    } else if let Some(err) = &self.doc_load_error {
                        h_flex()
                            .p_4()
                            .gap_2()
                            .rounded(theme.radius)
                            .border_1()
                            .border_color(red.opacity(0.35))
                            .bg(red.opacity(0.08))
                            .text_xs()
                            .text_color(red)
                            .child(Icon::new(LucideIcon::CircleAlert).small())
                            .child(div().flex_1().child(format!(
                                "Document not found on disk yet ({err}). Start the design session or click Reload from Disk."
                            )))
                            .into_any_element()
                    } else {
                        div()
                            .p_5()
                            .rounded(theme.radius_lg)
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.sidebar)
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child("No content written for this document yet.")
                            .into_any_element()
                    }),
            )
            .into_any_element()
    }

    pub(super) fn render_refinement_box(
        &self,
        refine_non_empty: bool,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        v_flex()
            .gap_2p5()
            .px_6()
            .py_4()
            .border_t_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child("What should be revised or expanded?"),
                    )
                    .when_some(self.attached_refine_lines, |row, attached| {
                        row.child(
                            h_flex()
                                .items_center()
                                .gap_1()
                                .pl_2()
                                .pr_1()
                                .py_0p5()
                                .rounded(theme.radius)
                                .border_1()
                                .border_color(theme.primary.opacity(0.4))
                                .bg(theme.primary.opacity(0.1))
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.primary)
                                .child(Icon::new(LucideIcon::Paperclip).xsmall())
                                .child(attached.label())
                                .child(
                                    Button::new("sd-detach-refine-lines")
                                        .ghost()
                                        .xsmall()
                                        .icon(Icon::new(LucideIcon::X).xsmall())
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.attached_refine_lines = None;
                                            cx.notify();
                                        })),
                                ),
                        )
                    }),
            )
            .child(Textarea::new(&self.refinement_input).h(px(88.)))
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("sd-cancel-refine")
                            .ghost()
                            .small()
                            .label("Cancel")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.is_refining = false;
                                this.attached_refine_lines = None;
                                this.refinement_input.update(cx, |input, cx| {
                                    input.set_value("", window, cx);
                                });
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("sd-submit-refine")
                            .primary()
                            .small()
                            .disabled(!refine_non_empty)
                            .label("Submit Refinement")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.submit_refinement(window, cx);
                            })),
                    ),
            )
    }
}
