use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::text::TextView;
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, Theme, h_flex, v_flex};
use gpui_kit::{
    AnyElement, ClipboardItem, Context, FontWeight, InteractiveElement as _, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit, ParentElement as _,
    ScrollWheelEvent, Styled as _, StyledImage as _, div, hsla, img, prelude::FluentBuilder as _,
    px,
};

use super::DiagramBuilderView;
use super::state::{DiagramPanelMode, FailedValidation, OpenMenu};

impl DiagramBuilderView {
    fn render_diagram_toolbar(&self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let has_diagram = !self.history.is_empty();
        let has_png = self.rendered_diagram.is_some();
        let can_undo = self.history.can_undo() && !self.is_generating;
        let can_redo = self.history.can_redo() && !self.is_generating;
        let zoom_label = if self.fit_to_view {
            "Fit".to_string()
        } else {
            format!("{}%", (self.zoom * 100.0).round() as i32)
        };
        let theme_icon = if self.diagram_theme.is_dark() {
            LucideIcon::Moon
        } else {
            LucideIcon::Sun
        };
        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);
        let red = hsla(0.0, 0.78, 0.55, 1.0);

        h_flex()
            .relative()
            .items_center()
            .justify_between()
            .flex_wrap()
            .gap_2()
            .px_4()
            .py_2p5()
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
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
                                let btn = Button::new("diagram-tab-preview")
                                    .xsmall()
                                    .icon(Icon::new(LucideIcon::Eye).xsmall())
                                    .label("Diagram")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.panel_mode = DiagramPanelMode::Diagram;
                                        this.open_menu = None;
                                        cx.notify();
                                    }));
                                if self.panel_mode == DiagramPanelMode::Diagram {
                                    btn.primary()
                                } else {
                                    btn.ghost()
                                }
                            })
                            .child({
                                let btn = Button::new("diagram-tab-code")
                                    .xsmall()
                                    .icon(Icon::new(LucideIcon::FileCode).xsmall())
                                    .label("Code")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.panel_mode = DiagramPanelMode::Code;
                                        this.open_menu = None;
                                        cx.notify();
                                    }));
                                if self.panel_mode == DiagramPanelMode::Code {
                                    btn.primary()
                                } else {
                                    btn.ghost()
                                }
                            }),
                    )
                    .child(div().w(px(1.)).h(px(18.)).bg(theme.border))
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new("diagram-undo")
                                    .ghost()
                                    .xsmall()
                                    .disabled(!can_undo)
                                    .icon(Icon::new(LucideIcon::Undo2).xsmall())
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.undo(window, cx);
                                    })),
                            )
                            .child(
                                Button::new("diagram-redo")
                                    .ghost()
                                    .xsmall()
                                    .disabled(!can_redo)
                                    .icon(Icon::new(LucideIcon::RotateCw).xsmall())
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.redo(window, cx);
                                    })),
                            ),
                    )
                    .when(self.panel_mode == DiagramPanelMode::Diagram, |row| {
                        row.child(div().w(px(1.)).h(px(18.)).bg(theme.border))
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        Button::new("diagram-zoom-out")
                                            .ghost()
                                            .xsmall()
                                            .disabled(!has_png)
                                            .label("−")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.zoom_out(cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("diagram-zoom-reset")
                                            .ghost()
                                            .xsmall()
                                            .disabled(!has_png)
                                            .label(zoom_label)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.reset_zoom(cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("diagram-zoom-in")
                                            .ghost()
                                            .xsmall()
                                            .disabled(!has_png)
                                            .icon(Icon::new(LucideIcon::Plus).xsmall())
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.zoom_in(cx);
                                            })),
                                    ),
                            )
                    }),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .when_some(self.feedback_notice.clone(), |row, fb| {
                        let (color, icon, msg) = match fb {
                            Ok(m) => (green, LucideIcon::Check, m),
                            Err(e) => (red, LucideIcon::CircleAlert, e),
                        };
                        row.child(
                            h_flex()
                                .items_center()
                                .gap_1()
                                .max_w(px(220.))
                                .px_2()
                                .py_0p5()
                                .rounded(theme.radius)
                                .bg(color.opacity(0.12))
                                .text_xs()
                                .text_color(color)
                                .child(Icon::new(icon).xsmall())
                                .child(div().truncate().child(msg)),
                        )
                    })
                    .child(
                        Button::new("diagram-theme-toggle")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(theme_icon).xsmall())
                            .label(self.diagram_theme.label())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_diagram_theme(window, cx);
                            })),
                    )
                    .child(
                        Button::new("diagram-copy-menu-btn")
                            .small()
                            .disabled(!has_diagram)
                            .icon(Icon::new(LucideIcon::Copy).xsmall())
                            .label("Copy")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_menu = match this.open_menu {
                                    Some(OpenMenu::Copy) => None,
                                    _ => Some(OpenMenu::Copy),
                                };
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("diagram-save-menu-btn")
                            .primary()
                            .small()
                            .disabled(!has_diagram)
                            .icon(Icon::new(LucideIcon::Save).xsmall())
                            .label("Save")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_menu = match this.open_menu {
                                    Some(OpenMenu::Save) => None,
                                    _ => Some(OpenMenu::Save),
                                };
                                cx.notify();
                            })),
                    ),
            )
    }

    fn render_open_menu_overlay(
        &self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.open_menu?;
        let has_png = self.rendered_diagram.is_some();

        let panel = match menu {
            OpenMenu::Copy => v_flex()
                .w(px(210.))
                .p_1p5()
                .gap_1()
                .rounded(theme.radius_lg)
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .child(
                    Button::new("diagram-copy-mmd")
                        .ghost()
                        .small()
                        .w_full()
                        .icon(Icon::new(LucideIcon::FileCode).small())
                        .label("Copy Mermaid Syntax")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.copy_mermaid_text(cx);
                        })),
                )
                .child(
                    Button::new("diagram-copy-png")
                        .ghost()
                        .small()
                        .w_full()
                        .disabled(!has_png)
                        .icon(Icon::new(LucideIcon::Copy).small())
                        .label("Copy PNG Image")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.copy_png_image(cx);
                        })),
                ),
            OpenMenu::Save => v_flex()
                .w(px(210.))
                .p_1p5()
                .gap_1()
                .rounded(theme.radius_lg)
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .child(
                    Button::new("diagram-save-mmd")
                        .ghost()
                        .small()
                        .w_full()
                        .icon(Icon::new(LucideIcon::FileCode).small())
                        .label("Save as Mermaid (.mmd)")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.save_export("mmd", window, cx);
                        })),
                )
                .child(
                    Button::new("diagram-save-svg")
                        .ghost()
                        .small()
                        .w_full()
                        .icon(Icon::new(LucideIcon::FileText).small())
                        .label("Save as SVG (.svg)")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.save_export("svg", window, cx);
                        })),
                )
                .child(
                    Button::new("diagram-save-png")
                        .ghost()
                        .small()
                        .w_full()
                        .icon(Icon::new(LucideIcon::Save).small())
                        .label("Save as PNG (.png)")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.save_export("png", window, cx);
                        })),
                ),
        };

        Some(
            div()
                .absolute()
                .top_2()
                .right_4()
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .child(panel)
                .into_any_element(),
        )
    }

    fn render_failed_validation_banner(
        &self,
        failed: &FailedValidation,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let red = hsla(0.0, 0.78, 0.55, 1.0);
        let mono_font = theme.mono_font_family.clone();
        let broken_for_copy = failed.broken_mermaid.clone();

        v_flex()
            .w_full()
            .gap_2()
            .px_4()
            .py_3()
            .border_b_1()
            .border_color(red.opacity(0.35))
            .bg(red.opacity(0.08))
            .child(
                h_flex()
                    .items_start()
                    .justify_between()
                    .gap_3()
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .items_start()
                            .gap_2()
                            .text_xs()
                            .text_color(red)
                            .child(Icon::new(LucideIcon::CircleAlert).small())
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_0p5()
                                    .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                                        "Failed to render valid Mermaid after {} auto-fix attempts",
                                        failed.attempts
                                    )))
                                    .child(div().child(failed.error.clone())),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1p5()
                            .flex_shrink_0()
                            .child(
                                Button::new("diagram-retry-fix")
                                    .primary()
                                    .xsmall()
                                    .disabled(self.is_generating)
                                    .icon(Icon::new(LucideIcon::RefreshCw).xsmall())
                                    .label("Retry Fix")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.trigger_retry_fix(window, cx);
                                    })),
                            )
                            .child(
                                Button::new("diagram-toggle-broken-code")
                                    .ghost()
                                    .xsmall()
                                    .icon(
                                        Icon::new(if self.showing_broken_source {
                                            LucideIcon::EyeOff
                                        } else {
                                            LucideIcon::Eye
                                        })
                                        .xsmall(),
                                    )
                                    .label(if self.showing_broken_source {
                                        "Hide Broken Code"
                                    } else {
                                        "View Broken Code"
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.showing_broken_source = !this.showing_broken_source;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("diagram-dismiss-broken")
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(LucideIcon::X).xsmall())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.failed_validation = None;
                                        this.showing_broken_source = false;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .when(self.showing_broken_source, |col| {
                col.child(
                    v_flex()
                        .gap_1p5()
                        .p_2p5()
                        .rounded(theme.radius)
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.background)
                        .child(
                            h_flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.muted_foreground)
                                        .child("Invalid Mermaid Source"),
                                )
                                .child(
                                    Button::new("diagram-copy-broken")
                                        .ghost()
                                        .xsmall()
                                        .icon(Icon::new(LucideIcon::Copy).xsmall())
                                        .label("Copy")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                broken_for_copy.clone(),
                                            ));
                                            this.set_feedback(
                                                Ok("Copied broken Mermaid".to_string()),
                                                cx,
                                            );
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .max_h(px(160.))
                                .overflow_y_scrollbar()
                                .font_family(mono_font)
                                .text_xs()
                                .text_color(theme.foreground)
                                .child(failed.broken_mermaid.clone()),
                        ),
                )
            })
    }

    pub(super) fn render_diagram_panel(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let canvas_bg = if self.diagram_theme.is_dark() {
            hsla(215.0 / 360.0, 0.21, 0.11, 1.0)
        } else {
            gpui_kit::white()
        };

        let content: AnyElement = match self.panel_mode {
            DiagramPanelMode::Diagram => {
                if let (Some(rendered), Some(image)) =
                    (self.rendered_diagram.as_ref(), self.rendered_image.as_ref())
                {
                    let img_el = if self.fit_to_view {
                        div()
                            .size_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .p_6()
                            .child(
                                img(image.clone())
                                    .max_w_full()
                                    .max_h_full()
                                    .object_fit(ObjectFit::Contain),
                            )
                            .into_any_element()
                    } else {
                        let w = (rendered.width * self.zoom).max(20.0);
                        let h = (rendered.height * self.zoom).max(20.0);
                        div()
                            .size_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .overflow_hidden()
                            .child(
                                div()
                                    .ml(px(self.pan_x))
                                    .mt(px(self.pan_y))
                                    .child(img(image.clone()).w(px(w)).h(px(h))),
                            )
                            .into_any_element()
                    };

                    div()
                        .id("diagram-canvas")
                        .relative()
                        .size_full()
                        .bg(canvas_bg)
                        .overflow_hidden()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, event: &MouseDownEvent, window, cx| {
                                this.open_menu = None;
                                this.root_focus_handle.focus(window, cx);
                                this.is_panning = true;
                                this.last_pan_pos =
                                    Some((event.position.x.into(), event.position.y.into()));
                                cx.notify();
                            }),
                        )
                        .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                            if !this.is_panning {
                                return;
                            }
                            let cur: (f32, f32) =
                                (event.position.x.into(), event.position.y.into());
                            if let Some((lx, ly)) = this.last_pan_pos {
                                this.fit_to_view = false;
                                this.pan_x += cur.0 - lx;
                                this.pan_y += cur.1 - ly;
                            }
                            this.last_pan_pos = Some(cur);
                            cx.notify();
                        }))
                        .on_mouse_up(
                            MouseButton::Left,
                            cx.listener(|this, _: &MouseUpEvent, _, cx| {
                                this.is_panning = false;
                                this.last_pan_pos = None;
                                cx.notify();
                            }),
                        )
                        .on_mouse_up_out(
                            MouseButton::Left,
                            cx.listener(|this, _: &MouseUpEvent, _, cx| {
                                this.is_panning = false;
                                this.last_pan_pos = None;
                                cx.notify();
                            }),
                        )
                        .on_scroll_wheel(cx.listener(|this, event: &ScrollWheelEvent, _, cx| {
                            let delta = event.delta.pixel_delta(px(16.0));
                            let dy: f32 = delta.y.into();
                            if dy.abs() > 0.0 {
                                this.fit_to_view = false;
                                let factor = if dy > 0.0 { 1.08 } else { 1.0 / 1.08 };
                                this.zoom = (this.zoom * factor).clamp(0.2, 4.0);
                                cx.notify();
                            }
                        }))
                        .child(img_el)
                        .when(self.is_generating, |canvas| {
                            canvas.child(
                                h_flex()
                                    .absolute()
                                    .bottom_4()
                                    .left_4()
                                    .items_center()
                                    .gap_2()
                                    .px_3()
                                    .py_1p5()
                                    .rounded(theme.radius)
                                    .border_1()
                                    .border_color(theme.border)
                                    .bg(theme.background)
                                    .text_xs()
                                    .text_color(theme.foreground)
                                    .child(Spinner::new().xsmall().color(theme.primary))
                                    .child("Updating diagram..."),
                            )
                        })
                        .into_any_element()
                } else if self.is_generating {
                    v_flex()
                        .size_full()
                        .items_center()
                        .justify_center()
                        .gap_3()
                        .child(Spinner::new().large().color(theme.primary))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.muted_foreground)
                                .child("Generating Mermaid diagram..."),
                        )
                        .into_any_element()
                } else {
                    v_flex()
                        .size_full()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .p_8()
                        .child(Icon::new(LucideIcon::Route).large())
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.muted_foreground)
                                .child("No valid diagram rendered yet."),
                        )
                        .into_any_element()
                }
            }
            DiagramPanelMode::Code => {
                let code = self.history.current().unwrap_or("");
                let fenced = format!("```mermaid\n{code}\n```");
                div()
                    .size_full()
                    .overflow_y_scrollbar()
                    .p_5()
                    .bg(theme.background)
                    .child(
                        TextView::markdown(("diagram-code-view", self.render_generation), fenced)
                            .selectable(true),
                    )
                    .into_any_element()
            }
        };

        v_flex()
            .size_full()
            .min_w_0()
            .bg(theme.background)
            .child(self.render_diagram_toolbar(theme, cx))
            .when_some(self.failed_validation.as_ref(), |col, failed| {
                col.child(self.render_failed_validation_banner(failed, theme, cx))
            })
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .child(content)
                    .when_some(self.render_open_menu_overlay(theme, cx), |pane, overlay| {
                        pane.child(overlay)
                    }),
            )
            .into_any_element()
    }
}
