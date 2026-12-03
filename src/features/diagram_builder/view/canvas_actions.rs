use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{ClipboardItem, Context, Focusable as _, Image, ImageFormat, KeyDownEvent, Window};

use crate::features::diagram_builder::renderer::{
    RenderedDiagram, render_png, render_svg, validate_and_render,
};
use crate::infrastructure::runtime::spawn_tokio;

use super::DiagramBuilderView;
use super::state::ViewScreen;

impl DiagramBuilderView {
    pub(super) fn apply_rendered_diagram(
        &mut self,
        rendered: RenderedDiagram,
        cx: &mut Context<Self>,
    ) {
        self.render_generation = self.render_generation.wrapping_add(1);
        let image = Arc::new(Image::from_bytes(
            ImageFormat::Png,
            rendered.png_bytes.clone(),
        ));
        self.rendered_diagram = Some(rendered);
        self.rendered_image = Some(image);
        cx.notify();
    }

    pub(super) fn rerender_active_snapshot(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(source) = self.history.current().map(str::to_string) else {
            return;
        };
        let theme = self.diagram_theme;
        self.render_generation = self.render_generation.wrapping_add(1);
        let gen_id = self.render_generation;
        let view = cx.entity();

        window
            .spawn(cx, async move |cx| {
                let res = spawn_tokio(async move { validate_and_render(&source, theme) }).await;
                let _ = cx.update(|_, cx| {
                    view.update(cx, |this, cx| {
                        if this.render_generation != gen_id {
                            return;
                        }
                        if let Ok(Ok(rendered)) = res {
                            this.rendered_image = Some(Arc::new(Image::from_bytes(
                                ImageFormat::Png,
                                rendered.png_bytes.clone(),
                            )));
                            this.rendered_diagram = Some(rendered);
                            cx.notify();
                        }
                    });
                });
            })
            .detach();
    }

    pub(super) fn undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_generating || !self.history.can_undo() {
            return;
        }
        if self.history.undo().is_some() {
            self.open_menu = None;
            self.rerender_active_snapshot(window, cx);
            cx.notify();
        }
    }

    pub(super) fn redo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_generating || !self.history.can_redo() {
            return;
        }
        if self.history.redo().is_some() {
            self.open_menu = None;
            self.rerender_active_snapshot(window, cx);
            cx.notify();
        }
    }

    pub(super) fn toggle_diagram_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.diagram_theme = self.diagram_theme.toggle();
        self.user_overrode_diagram_theme = true;
        self.open_menu = None;
        self.rerender_active_snapshot(window, cx);
        cx.notify();
    }

    pub(super) fn zoom_in(&mut self, cx: &mut Context<Self>) {
        self.fit_to_view = false;
        self.zoom = (self.zoom * 1.2).clamp(0.2, 4.0);
        cx.notify();
    }

    pub(super) fn zoom_out(&mut self, cx: &mut Context<Self>) {
        self.fit_to_view = false;
        self.zoom = (self.zoom / 1.2).clamp(0.2, 4.0);
        cx.notify();
    }

    pub(super) fn reset_zoom(&mut self, cx: &mut Context<Self>) {
        self.fit_to_view = true;
        self.zoom = 1.0;
        self.pan_x = 0.0;
        self.pan_y = 0.0;
        cx.notify();
    }

    pub(super) fn set_feedback(
        &mut self,
        outcome: Result<String, String>,
        cx: &mut Context<Self>,
    ) {
        self.feedback_notice = Some(outcome);
        self.feedback_generation = self.feedback_generation.wrapping_add(1);
        let gen_id = self.feedback_generation;
        cx.notify();
        let view = cx.entity();
        cx.spawn(async move |_, cx| {
            cx.background_executor().timer(Duration::from_secs(3)).await;
            view.update(cx, |this, cx| {
                if this.feedback_generation == gen_id {
                    this.feedback_notice = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn copy_mermaid_text(&mut self, cx: &mut Context<Self>) {
        let Some(src) = self.history.current().map(str::to_string) else {
            return;
        };
        self.open_menu = None;
        cx.write_to_clipboard(ClipboardItem::new_string(src));
        self.set_feedback(Ok("Copied Mermaid syntax".to_string()), cx);
    }

    pub(super) fn copy_png_image(&mut self, cx: &mut Context<Self>) {
        let Some(ref rendered) = self.rendered_diagram else {
            return;
        };
        self.open_menu = None;
        let image = Image::from_bytes(ImageFormat::Png, rendered.png_bytes.clone());
        cx.write_to_clipboard(ClipboardItem::new_image(&image));
        self.set_feedback(Ok("Copied PNG image".to_string()), cx);
    }

    pub(super) fn save_export(
        &mut self,
        ext: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(source) = self.history.current().map(str::to_string) else {
            return;
        };
        self.open_menu = None;
        let theme = self.diagram_theme;
        let start_dir = self
            .active_project_dir
            .clone()
            .filter(|p| p.is_dir())
            .unwrap_or_else(std::env::temp_dir);
        let suggested = format!("diagram.{ext}");
        let receiver = cx.prompt_for_new_path(&start_dir, Some(&suggested));
        let view = cx.entity();

        window
            .spawn(cx, async move |cx| {
                let Ok(Ok(Some(path))) = receiver.await else {
                    return;
                };
                let write_path = path.clone();
                let res = spawn_tokio(async move {
                    let bytes: Vec<u8> = match ext {
                        "mmd" => source.into_bytes(),
                        "svg" => render_svg(&source, theme)
                            .map_err(anyhow::Error::msg)?
                            .into_bytes(),
                        "png" => render_png(&source, theme).map_err(anyhow::Error::msg)?,
                        _ => anyhow::bail!("Unsupported export format: {ext}"),
                    };
                    tokio::fs::write(&write_path, &bytes).await?;
                    Ok::<_, anyhow::Error>(write_path.to_string_lossy().to_string())
                })
                .await;

                let outcome = match res {
                    Ok(Ok(saved)) => Ok(format!("Saved {saved}")),
                    Ok(Err(err)) => Err(err.to_string()),
                    Err(err) => Err(err.to_string()),
                };
                let _ = cx.update(|_, cx| {
                    view.update(cx, |this, cx| {
                        this.set_feedback(outcome, cx);
                    });
                });
            })
            .detach();
    }

    pub(super) fn handle_workspace_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.screen != ViewScreen::Workspace || self.is_generating {
            return;
        }
        if self
            .change_input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
        {
            return;
        }

        let mods = &event.keystroke.modifiers;
        #[cfg(target_os = "macos")]
        let primary_mod = mods.platform && !mods.control && !mods.alt;
        #[cfg(not(target_os = "macos"))]
        let primary_mod = mods.control && !mods.platform && !mods.alt;

        if !primary_mod {
            return;
        }

        let key = event.keystroke.key.as_str();
        if key.eq_ignore_ascii_case("z") && !mods.shift {
            self.undo(window, cx);
            cx.stop_propagation();
        } else if (key.eq_ignore_ascii_case("z") && mods.shift)
            || (cfg!(not(target_os = "macos")) && key.eq_ignore_ascii_case("y") && !mods.shift)
        {
            self.redo(window, cx);
            cx.stop_propagation();
        }
    }
}
