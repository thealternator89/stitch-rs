use std::path::PathBuf;

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, Size, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::{Context, ParentElement as _, Styled as _, Window, div, hsla, px};

use crate::infrastructure::runtime::spawn_tokio;
use crate::ui::components::browse_single_directory;

use super::SettingsView;

impl SettingsView {
    pub(super) fn scan_worktrees(
        &mut self,
        base_dir: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(dir) = base_dir else {
            self.orphaned_worktrees.clear();
            self.scanning_worktrees = false;
            cx.notify();
            return;
        };

        self.scanning_worktrees = true;
        cx.notify();

        let git_service = self.git_service.clone();
        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let res = spawn_tokio(async move { git_service.check_worktrees(&dir) }).await;
                let _ = cx.update(|_, cx| {
                    view.update(cx, |this, cx| {
                        this.scanning_worktrees = false;
                        if let Ok(check) = res {
                            this.orphaned_worktrees = check.directories;
                        }
                        cx.notify();
                    });
                });
            })
            .detach();
    }

    pub(super) fn confirm_and_clean_worktrees(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let count = self.orphaned_worktrees.len();
        if count == 0 {
            return;
        }
        let Some(base_dir) = self
            .app_state
            .read(cx)
            .settings
            .git_worktree_base_dir
            .clone()
        else {
            return;
        };

        let view = cx.entity();
        let git_service = self.git_service.clone();
        let dir_label = base_dir.to_string_lossy().to_string();

        window.open_dialog(cx, move |dialog, _window, cx| {
            let theme = cx.theme();
            let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);
            let view_for_confirm = view.clone();
            let git_for_confirm = git_service.clone();
            let dir_for_confirm = base_dir.clone();

            dialog
                .w(px(460.))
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
                        .child("Clean Up Orphaned Worktrees"),
                )
                .child(
                    v_flex()
                        .gap_2()
                        .text_sm()
                        .text_color(theme.foreground)
                        .child(format!(
                            "Remove {count} orphaned worktree directory(s) from:"
                        ))
                        .child(
                            div()
                                .p_2p5()
                                .rounded(theme.radius)
                                .bg(theme.sidebar)
                                .border_1()
                                .border_color(theme.border)
                                .font_family(theme.mono_font_family.clone())
                                .text_xs()
                                .child(dir_label.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("Only inactive Stitch worktrees not attached to running tasks will be removed."),
                        ),
                )
                .footer(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("worktree-cleanup-cancel")
                                .ghost()
                                .label("Cancel")
                                .on_click(|_, window, cx| {
                                    window.close_dialog(cx);
                                }),
                        )
                        .child(
                            Button::new("worktree-cleanup-confirm")
                                .danger()
                                .icon(Icon::new(LucideIcon::Trash).small())
                                .label("Clean Up")
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let view = view_for_confirm.clone();
                                    let git = git_for_confirm.clone();
                                    let dir = dir_for_confirm.clone();
                                    view.update(cx, |this, cx| {
                                        this.cleaning_worktrees = true;
                                        this.worktree_cleanup_feedback = None;
                                        cx.notify();
                                    });
                                    window
                                        .spawn(cx, async move |cx| {
                                            let res = spawn_tokio(async move {
                                                git.clean_worktrees(&dir).await
                                            })
                                            .await;
                                            let _ = cx.update(|window, cx| {
                                                view.update(cx, |this, cx| {
                                                    this.cleaning_worktrees = false;
                                                    match res {
                                                        Ok(clean) if clean.errors.is_empty() => {
                                                            this.worktree_cleanup_feedback = Some(format!(
                                                                "Cleaned up {} directory(s).",
                                                                clean.removed
                                                            ));
                                                        }
                                                        Ok(clean) => {
                                                            this.worktree_cleanup_feedback = Some(format!(
                                                                "Removed {} directory(s) with {} error(s): {}",
                                                                clean.removed,
                                                                clean.errors.len(),
                                                                clean.errors.join("; ")
                                                            ));
                                                        }
                                                        Err(err) => {
                                                            this.worktree_cleanup_feedback = Some(format!(
                                                                "Cleanup failed: {err}"
                                                            ));
                                                        }
                                                    }
                                                    let current_dir = this
                                                        .app_state
                                                        .read(cx)
                                                        .settings
                                                        .git_worktree_base_dir
                                                        .clone();
                                                    this.scan_worktrees(current_dir, window, cx);
                                                });
                                            });
                                        })
                                        .detach();
                                }),
                        ),
                )
        });
    }

    pub(super) fn save_worktree_dir_from_input(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let raw = self.worktree_dir_input.read(cx).value().to_string();
        let trimmed = raw.trim();
        let next_dir = if trimmed.is_empty() {
            None
        } else {
            Some(PathBuf::from(trimmed))
        };

        let changed = self.app_state.update(cx, |state, cx| {
            if state.settings.git_worktree_base_dir != next_dir {
                state.settings.git_worktree_base_dir = next_dir.clone();
                if let Err(err) = state.save_settings() {
                    eprintln!("Warning: failed to save worktree directory: {err}");
                }
                cx.notify();
                true
            } else {
                false
            }
        });

        if changed {
            self.worktree_cleanup_feedback = None;
            self.scan_worktrees(next_dir, window, cx);
        }
    }

    pub(super) fn browse_worktree_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.entity();
        browse_single_directory(
            "Select Worktree Base Directory",
            window,
            cx,
            move |selected, window, cx| {
                view.update(cx, |this, cx| {
                    let path_str = selected.to_string_lossy().to_string();
                    this.worktree_dir_input.update(cx, |input, cx| {
                        input.set_value(path_str, window, cx);
                    });
                    this.app_state.update(cx, |state, cx| {
                        state.settings.git_worktree_base_dir = Some(selected.clone());
                        if let Err(err) = state.save_settings() {
                            eprintln!("Warning: failed to save worktree directory: {err}");
                        }
                        cx.notify();
                    });
                    this.worktree_cleanup_feedback = None;
                    this.scan_worktrees(Some(selected), window, cx);
                });
            },
        );
    }

    pub(super) fn clear_worktree_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.worktree_dir_input.update(cx, |input, cx| {
            input.set_value("", window, cx);
        });
        self.app_state.update(cx, |state, cx| {
            state.settings.git_worktree_base_dir = None;
            if let Err(err) = state.save_settings() {
                eprintln!("Warning: failed to clear worktree directory: {err}");
            }
            cx.notify();
        });
        self.worktree_cleanup_feedback = None;
        self.scan_worktrees(None, window, cx);
    }

    pub(super) fn save_solution_design_dir_from_input(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let raw = self.solution_design_dir_input.read(cx).value().to_string();
        let trimmed = raw.trim();
        let next_dir = if trimmed.is_empty() {
            None
        } else {
            Some(PathBuf::from(trimmed))
        };

        self.last_synced_solution_design_dir = next_dir.clone();
        self.app_state.update(cx, |state, cx| {
            if state.settings.solution_design_base_dir != next_dir {
                state.settings.solution_design_base_dir = next_dir;
                if let Err(err) = state.save_settings() {
                    eprintln!("Warning: failed to save solution_design_base_dir: {err}");
                }
                cx.notify();
            }
        });
    }

    pub(super) fn browse_solution_design_dir(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.entity();
        browse_single_directory(
            "Select Solution Design Base Directory",
            window,
            cx,
            move |selected, window, cx| {
                view.update(cx, |this, cx| {
                    let path_str = selected.to_string_lossy().to_string();
                    this.last_synced_solution_design_dir = Some(selected.clone());
                    this.solution_design_dir_input.update(cx, |input, cx| {
                        input.set_value(path_str, window, cx);
                    });
                    this.app_state.update(cx, |state, cx| {
                        state.settings.solution_design_base_dir = Some(selected);
                        if let Err(err) = state.save_settings() {
                            eprintln!("Warning: failed to save solution_design_base_dir: {err}");
                        }
                        cx.notify();
                    });
                });
            },
        );
    }

    pub(super) fn clear_solution_design_dir(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.last_synced_solution_design_dir = None;
        self.solution_design_dir_input.update(cx, |input, cx| {
            input.set_value("", window, cx);
        });
        self.app_state.update(cx, |state, cx| {
            state.settings.solution_design_base_dir = None;
            if let Err(err) = state.save_settings() {
                eprintln!("Warning: failed to clear solution_design_base_dir: {err}");
            }
            cx.notify();
        });
    }
}
