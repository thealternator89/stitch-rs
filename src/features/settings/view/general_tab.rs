use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, Theme, h_flex, v_flex,
};
use gpui_kit::{
    Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px,
};

use crate::app_state::{check_for_updates, install_ready_update};
use crate::infrastructure::constants::APP_VERSION;
use crate::infrastructure::updater::UpdateStatus;
use crate::types::ThemeMode;
use crate::ui::components::open_update_modal;

use super::SettingsView;

impl SettingsView {
    pub(super) fn render_general_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        v_flex()
            .gap_5()
            .max_w(px(760.))
            .child(
                v_flex()
                    .gap_0p5()
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("General"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Appearance preferences and isolated Git worktree defaults."),
                    ),
            )
            .child(self.render_theme_card(&theme, cx))
            .child(self.render_worktree_card(&theme, cx))
            .child(self.render_solution_design_card(&theme, cx))
            .child(self.render_tool_guides_card(&theme, cx))
            .child(self.render_updates_card(&theme, cx))
    }

    fn render_theme_card(&self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let current_mode = self.app_state.read(cx).settings.theme;
        let mode_button = |id: &'static str, mode: ThemeMode, icon: LucideIcon| {
            let is_active = current_mode == mode;
            let app_state = self.app_state.clone();
            let btn = Button::new(id)
                .icon(Icon::new(icon).small())
                .label(mode.label())
                .on_click(move |_, window, cx| {
                    app_state.update(cx, |state, cx| {
                        state.set_theme_mode(mode, window, cx);
                        cx.notify();
                    });
                });
            if is_active {
                btn.primary()
            } else {
                btn.ghost()
            }
        };

        v_flex()
            .p_5()
            .gap_4()
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Interface Theme"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Choose Light, Dark, or Auto to track your system appearance."),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(mode_button(
                        "theme-auto",
                        ThemeMode::Auto,
                        LucideIcon::Monitor,
                    ))
                    .child(mode_button(
                        "theme-light",
                        ThemeMode::Light,
                        LucideIcon::Sun,
                    ))
                    .child(mode_button("theme-dark", ThemeMode::Dark, LucideIcon::Moon)),
            )
    }

    fn render_worktree_card(&self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.app_state.read(cx);
        let worktree_enabled = state.settings.git_worktree_enabled;
        let has_worktree_dir = state.settings.git_worktree_base_dir.is_some();
        let app_state_for_switch = self.app_state.clone();

        v_flex()
            .p_5()
            .gap_4()
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .w_full()
                    .child(
                        v_flex()
                            .gap_1()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Enable Git Worktree Support"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("Run T-Shirt Estimation, Story Elaboration, and PR Reviews in isolated temporary Git worktrees so your working directory stays clean."),
                            ),
                    )
                    .child(
                        div().flex_shrink_0().child(
                            Switch::new("worktree-enabled-switch")
                                .checked(worktree_enabled)
                                .on_change(move |checked, _, cx| {
                                    app_state_for_switch.update(cx, |state, cx| {
                                        state.settings.git_worktree_enabled = *checked;
                                        if let Err(err) = state.save_settings() {
                                            eprintln!(
                                                "Warning: failed to save git_worktree_enabled: {err}"
                                            );
                                        }
                                        cx.notify();
                                    });
                                }),
                        ),
                    ),
            )
            .child(div().h(px(1.)).w_full().bg(theme.border))
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child("Worktree Base Directory"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Directory where temporary detached worktrees are created when Git Worktree Support is enabled."),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Input::new(&self.worktree_dir_input)),
                            )
                            .child(
                                Button::new("browse-worktree-dir")
                                    .icon(Icon::new(LucideIcon::FolderOpen).small())
                                    .label("Browse...")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.browse_worktree_dir(window, cx);
                                    })),
                            )
                            .when(has_worktree_dir, |row| {
                                row.child(
                                    Button::new("clear-worktree-dir")
                                        .ghost()
                                        .icon(Icon::new(LucideIcon::X).small())
                                        .label("Clear")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.clear_worktree_dir(window, cx);
                                        })),
                                )
                            }),
                    )
                    .child(
                        v_flex()
                            .pt_2()
                            .gap_2()
                            .child(
                                h_flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_3()
                                    .p_3()
                                    .rounded(theme.radius)
                                    .bg(theme.background)
                                    .border_1()
                                    .border_color(theme.border)
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap_2()
                                            .flex_1()
                                            .min_w_0()
                                            .when(self.scanning_worktrees, |row| {
                                                row.child(Spinner::new().xsmall())
                                            })
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(theme.muted_foreground)
                                                    .child(if !has_worktree_dir {
                                                        "Set a Worktree Base Directory to scan for orphaned worktrees.".to_string()
                                                    } else if self.scanning_worktrees {
                                                        "Scanning for orphaned worktrees...".to_string()
                                                    } else if self.orphaned_worktrees.is_empty() {
                                                        "No orphaned worktrees found.".to_string()
                                                    } else {
                                                        format!(
                                                            "Found {} directory(s) to clean up",
                                                            self.orphaned_worktrees.len()
                                                        )
                                                    }),
                                            ),
                                    )
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap_1p5()
                                            .child(
                                                Button::new("rescan-worktrees")
                                                    .ghost()
                                                    .small()
                                                    .disabled(
                                                        !has_worktree_dir
                                                            || self.scanning_worktrees
                                                            || self.cleaning_worktrees,
                                                    )
                                                    .icon(
                                                        Icon::new(LucideIcon::RefreshCw).xsmall(),
                                                    )
                                                    .label("Rescan")
                                                    .on_click(cx.listener(
                                                        |this, _, window, cx| {
                                                            let dir = this
                                                                .app_state
                                                                .read(cx)
                                                                .settings
                                                                .git_worktree_base_dir
                                                                .clone();
                                                            this.scan_worktrees(dir, window, cx);
                                                        },
                                                    )),
                                            )
                                            .child(
                                                Button::new("clean-worktrees")
                                                    .small()
                                                    .disabled(
                                                        self.orphaned_worktrees.is_empty()
                                                            || self.scanning_worktrees
                                                            || self.cleaning_worktrees,
                                                    )
                                                    .loading(self.cleaning_worktrees)
                                                    .icon(Icon::new(LucideIcon::Trash).xsmall())
                                                    .label("Clean Up")
                                                    .on_click(cx.listener(
                                                        |this, _, window, cx| {
                                                            this.confirm_and_clean_worktrees(
                                                                window, cx,
                                                            );
                                                        },
                                                    )),
                                            ),
                                    ),
                            )
                            .when_some(self.worktree_cleanup_feedback.clone(), |col, msg| {
                                col.child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(msg),
                                )
                            }),
                    ),
            )
    }

    fn render_solution_design_card(
        &self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let has_solution_design_dir = self
            .app_state
            .read(cx)
            .settings
            .solution_design_base_dir
            .is_some();

        v_flex()
            .p_5()
            .gap_4()
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Solution Design Directory"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Base folder where Solution Designer stores project subdirectories, Markdown documents, and .stitch.json metadata."),
                    ),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.solution_design_dir_input)),
                    )
                    .child(
                        Button::new("browse-solution-design-dir")
                            .icon(Icon::new(LucideIcon::FolderOpen).small())
                            .label("Browse...")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.browse_solution_design_dir(window, cx);
                            })),
                    )
                    .when(has_solution_design_dir, |row| {
                        row.child(
                            Button::new("clear-solution-design-dir")
                                .ghost()
                                .icon(Icon::new(LucideIcon::X).small())
                                .label("Clear")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.clear_solution_design_dir(window, cx);
                                })),
                        )
                    }),
            )
    }

    fn render_tool_guides_card(&self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let tool_guides = &self.app_state.read(cx).settings.tool_guides;
        let show_on_first_visit = tool_guides.show_on_first_visit;
        let seen_count = tool_guides.seen_tools.len();
        let app_state_for_switch = self.app_state.clone();
        let app_state_for_reset = self.app_state.clone();

        let seen_label = match seen_count {
            0 => "No tool guides marked as seen yet.".to_string(),
            1 => "1 tool guide marked as seen.".to_string(),
            n => format!("{n} tool guides marked as seen."),
        };

        v_flex()
            .p_5()
            .gap_4()
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Tool Guides"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Control first-time walkthrough guides across Stitch tools."),
                    ),
            )
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .w_full()
                    .child(
                        v_flex()
                            .gap_0p5()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child("Show tool guides on first visit"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("Automatically open a walkthrough guide the first time you visit a tool."),
                            ),
                    )
                    .child(
                        div().flex_shrink_0().child(
                            Switch::new("tool-guides-first-visit-switch")
                                .checked(show_on_first_visit)
                                .on_change(move |checked, _, cx| {
                                    app_state_for_switch.update(cx, |state, cx| {
                                        state.set_show_tool_guides_on_first_visit(*checked);
                                        cx.notify();
                                    });
                                }),
                        ),
                    ),
            )
            .child(div().h(px(1.)).w_full().bg(theme.border))
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .p_3()
                    .rounded(theme.radius)
                    .bg(theme.background)
                    .border_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(seen_label),
                    )
                    .child(
                        Button::new("reset-seen-tool-guides")
                            .small()
                            .disabled(seen_count == 0)
                            .icon(Icon::new(LucideIcon::RotateCcw).xsmall())
                            .label("Reset Seen Guides")
                            .on_click(move |_, _, cx| {
                                app_state_for_reset.update(cx, |state, cx| {
                                    state.reset_seen_tool_guides();
                                    cx.notify();
                                });
                            }),
                    ),
            )
    }

    fn render_updates_card(&self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.app_state.read(cx);
        let update_status = state.update_status.clone();
        let auto_check_updates = state.settings.updates.auto_check;
        let auto_download_updates = state.settings.updates.auto_download;
        let skipped_update_version = state.settings.updates.skipped_version.clone();
        let last_update_check = state.last_update_check;
        let can_auto_install_updates = state.updater_service.can_auto_install();

        let app_state_for_auto_check = self.app_state.clone();
        let app_state_for_auto_download = self.app_state.clone();
        let app_state_for_check_btn = self.app_state.clone();
        let app_state_for_view_update = self.app_state.clone();
        let app_state_for_install_update = self.app_state.clone();
        let app_state_for_clear_skip = self.app_state.clone();

        let is_updater_disabled = matches!(update_status, UpdateStatus::Disabled { .. });
        let is_checking_updates = matches!(update_status, UpdateStatus::Checking);
        let is_downloading_update = matches!(update_status, UpdateStatus::Downloading { .. });
        let is_installing_update = matches!(update_status, UpdateStatus::Installing { .. });

        let update_status_text = match &update_status {
            UpdateStatus::Disabled { reason } => reason.clone(),
            UpdateStatus::Idle => match last_update_check {
                Some(ts) => format!("Last checked at {}", ts.format("%H:%M UTC")),
                None => "Not checked yet.".to_string(),
            },
            UpdateStatus::Checking => "Checking for updates...".to_string(),
            UpdateStatus::UpToDate { checked_at } => {
                format!(
                    "Up to date (checked at {}).",
                    checked_at.format("%H:%M UTC")
                )
            }
            UpdateStatus::Available { info, .. } => {
                format!("Update v{} is available.", info.version)
            }
            UpdateStatus::Downloading {
                info,
                downloaded_bytes,
                total_bytes,
            } => match total_bytes {
                Some(total) if *total > 0 => {
                    let pct = ((*downloaded_bytes as f64 / *total as f64) * 100.0)
                        .round()
                        .clamp(0.0, 100.0) as u64;
                    format!("Downloading v{} ({pct}%)...", info.version)
                }
                _ => format!("Downloading v{}...", info.version),
            },
            UpdateStatus::ReadyToInstall { info, .. } => {
                format!("Update v{} is ready to install.", info.version)
            }
            UpdateStatus::Installing { info } => {
                format!("Preparing v{} installer...", info.version)
            }
            UpdateStatus::Error { message, .. } => format!("Update check failed: {message}"),
        };

        v_flex()
            .p_5()
            .gap_4()
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        v_flex()
                            .gap_1()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Application Updates"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("Check GitHub Releases for new versions of Stitch."),
                            ),
                    )
                    .child(
                        div()
                            .px_2()
                            .py_0p5()
                            .rounded(theme.radius)
                            .bg(theme.background)
                            .border_1()
                            .border_color(theme.border)
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(format!("Version {APP_VERSION}")),
                    ),
            )
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .p_3()
                    .rounded(theme.radius)
                    .bg(theme.background)
                    .border_1()
                    .border_color(theme.border)
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .flex_1()
                            .min_w_0()
                            .when(
                                is_checking_updates
                                    || is_downloading_update
                                    || is_installing_update,
                                |row| row.child(Spinner::new().xsmall()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(update_status_text),
                            ),
                    )
                    .child(match &update_status {
                        UpdateStatus::ReadyToInstall { .. } => {
                            Button::new("settings-restart-install-update")
                                .primary()
                                .small()
                                .icon(Icon::new(LucideIcon::RefreshCw).xsmall())
                                .label("Restart & Install")
                                .on_click(move |_, window, cx| {
                                    install_ready_update(
                                        app_state_for_install_update.clone(),
                                        window,
                                        cx,
                                    );
                                })
                        }
                        UpdateStatus::Available { .. } | UpdateStatus::Downloading { .. } => {
                            Button::new("settings-view-update")
                                .outline()
                                .small()
                                .icon(Icon::new(LucideIcon::Download).xsmall())
                                .label("View Update")
                                .on_click(move |_, window, cx| {
                                    open_update_modal(
                                        app_state_for_view_update.clone(),
                                        window,
                                        cx,
                                    );
                                })
                        }
                        _ => Button::new("settings-check-updates")
                            .small()
                            .disabled(
                                is_updater_disabled
                                    || is_checking_updates
                                    || is_installing_update,
                            )
                            .loading(is_checking_updates)
                            .icon(Icon::new(LucideIcon::RefreshCw).xsmall())
                            .label(if is_checking_updates {
                                "Checking..."
                            } else {
                                "Check for Updates"
                            })
                            .on_click(move |_, window, cx| {
                                check_for_updates(
                                    app_state_for_check_btn.clone(),
                                    true,
                                    window,
                                    cx,
                                );
                            }),
                    }),
            )
            .child(div().h(px(1.)).w_full().bg(theme.border))
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .w_full()
                    .child(
                        v_flex()
                            .gap_0p5()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child("Automatically check for updates"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("Periodically check GitHub Releases in the background."),
                            ),
                    )
                    .child(
                        div().flex_shrink_0().child(
                            Switch::new("updates-auto-check-switch")
                                .checked(auto_check_updates)
                                .on_change(move |checked, _, cx| {
                                    app_state_for_auto_check.update(cx, |state, cx| {
                                        state.settings.updates.auto_check = *checked;
                                        if let Err(err) = state.save_settings() {
                                            eprintln!(
                                                "Warning: failed to save updates.auto_check: {err}"
                                            );
                                        }
                                        cx.notify();
                                    });
                                }),
                        ),
                    ),
            )
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .w_full()
                    .child(
                        v_flex()
                            .gap_0p5()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child("Automatically download updates in background"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(if can_auto_install_updates {
                                        "Download and verify new installers automatically before prompting to restart."
                                    } else {
                                        "Download and verify new installers automatically (auto-install is currently Windows-only)."
                                    }),
                            ),
                    )
                    .child(
                        div().flex_shrink_0().child(
                            Switch::new("updates-auto-download-switch")
                                .checked(auto_download_updates)
                                .on_change(move |checked, _, cx| {
                                    app_state_for_auto_download.update(cx, |state, cx| {
                                        state.settings.updates.auto_download = *checked;
                                        if let Err(err) = state.save_settings() {
                                            eprintln!(
                                                "Warning: failed to save updates.auto_download: {err}"
                                            );
                                        }
                                        cx.notify();
                                    });
                                }),
                        ),
                    ),
            )
            .when_some(skipped_update_version, |card, skipped_ver| {
                card.child(div().h(px(1.)).w_full().bg(theme.border)).child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(format!("Skipped version v{skipped_ver}")),
                        )
                        .child(
                            Button::new("clear-skipped-update-version")
                                .ghost()
                                .xsmall()
                                .label("Clear")
                                .on_click(move |_, _, cx| {
                                    app_state_for_clear_skip.update(cx, |state, cx| {
                                        state.clear_skipped_update_version();
                                        cx.notify();
                                    });
                                }),
                        ),
                )
            })
    }
}
