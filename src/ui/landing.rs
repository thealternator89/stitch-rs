use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, Theme, ThemeMode as UiThemeMode, h_flex, v_flex,
};
use gpui_kit::{
    AnyElement, App, Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement, ObjectFit,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, StyledImage as _, div, hsla,
    img, prelude::FluentBuilder as _, px,
};

use crate::app_state::AppState;
use crate::infrastructure::updater::UpdateStatus;
use crate::types::{AppSettings, CopilotAuthStatus};
use crate::ui::components::open_update_modal;

#[derive(Debug, Clone, PartialEq, Eq)]
struct UpdateBannerInfo {
    label: String,
    is_spinning: bool,
    clickable: bool,
}

fn resolve_issue_tracker_status(settings: &AppSettings) -> Option<&'static str> {
    match settings.sources.issues.trim() {
        "azureDevOps" if settings.connectors.is_azure_configured() => Some("Azure DevOps"),
        "github" if settings.connectors.is_github_configured() => Some("GitHub"),
        _ => None,
    }
}

fn resolve_code_status(settings: &AppSettings) -> Option<&'static str> {
    match settings.sources.code.trim() {
        "azureDevOps" if settings.connectors.is_azure_configured() => Some("Azure DevOps"),
        "github" if settings.connectors.is_github_configured() => Some("GitHub"),
        _ => None,
    }
}

fn resolve_documentation_status(settings: &AppSettings) -> Option<&'static str> {
    match settings.sources.docs.trim() {
        "atlassian" if settings.connectors.is_atlassian_configured() => {
            Some("Atlassian Confluence")
        }
        _ => None,
    }
}

fn describe_update_banner(status: &UpdateStatus) -> Option<UpdateBannerInfo> {
    match status {
        UpdateStatus::Available { info, .. } => Some(UpdateBannerInfo {
            label: format!("Update v{} available", info.version),
            is_spinning: false,
            clickable: true,
        }),
        UpdateStatus::Downloading {
            info,
            downloaded_bytes,
            total_bytes,
        } => {
            let label = match total_bytes {
                Some(total) if *total > 0 => {
                    let pct = ((*downloaded_bytes as f64 / *total as f64) * 100.0)
                        .round()
                        .clamp(0.0, 100.0) as u64;
                    format!("Downloading update v{} ({pct}%)", info.version)
                }
                _ => format!("Downloading update v{}...", info.version),
            };
            Some(UpdateBannerInfo {
                label,
                is_spinning: true,
                clickable: true,
            })
        }
        UpdateStatus::ReadyToInstall { info, .. } => Some(UpdateBannerInfo {
            label: format!("Update v{} ready to install", info.version),
            is_spinning: false,
            clickable: true,
        }),
        UpdateStatus::Installing { info } => Some(UpdateBannerInfo {
            label: format!("Installing update v{}...", info.version),
            is_spinning: true,
            clickable: false,
        }),
        UpdateStatus::Disabled { .. }
        | UpdateStatus::Idle
        | UpdateStatus::Checking
        | UpdateStatus::UpToDate { .. }
        | UpdateStatus::Error { .. } => None,
    }
}

fn render_status_row(
    icon: LucideIcon,
    label: &'static str,
    value: AnyElement,
    show_divider: bool,
    theme: &Theme,
) -> AnyElement {
    h_flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap_4()
        .px_4()
        .py_2p5()
        .when(show_divider, |row| {
            row.border_t_1().border_color(theme.border)
        })
        .child(
            h_flex()
                .items_center()
                .gap_2()
                .child(Icon::new(icon).small().text_color(theme.muted_foreground))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.foreground)
                        .child(label),
                ),
        )
        .child(value)
        .into_any_element()
}

fn render_dot_value(dot_color: Hsla, text: String, text_color: Hsla) -> AnyElement {
    h_flex()
        .items_center()
        .gap_2()
        .child(div().size(px(8.)).rounded_full().bg(dot_color))
        .child(div().text_xs().text_color(text_color).child(text))
        .into_any_element()
}

fn render_service_value(provider: Option<&'static str>, theme: &Theme, green: Hsla) -> AnyElement {
    match provider {
        Some(name) => render_dot_value(green, name.to_string(), theme.foreground),
        None => render_dot_value(
            theme.muted_foreground.opacity(0.45),
            "Not configured".to_string(),
            theme.muted_foreground,
        ),
    }
}

/// Renders the initial workspace landing page shown before any tool is selected from the sidebar.
pub fn render_landing_page(app_state: &Entity<AppState>, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let is_dark = matches!(theme.mode, UiThemeMode::Dark);
    let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);
    let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);
    let blue = hsla(217.0 / 360.0, 0.91, 0.60, 1.0);

    let (update_banner, copilot_auth, issue_status, code_status, docs_status) = {
        let state = app_state.read(cx);
        (
            describe_update_banner(&state.update_status),
            state.copilot_auth.clone(),
            resolve_issue_tracker_status(&state.settings),
            resolve_code_status(&state.settings),
            resolve_documentation_status(&state.settings),
        )
    };

    let hero = v_flex()
        .items_center()
        .gap_3()
        .pt_2()
        .child(
            img(crate::branding::logo_full_image(is_dark))
                .w(px(562.))
                .h(px(231.))
                .max_w_full()
                .object_fit(ObjectFit::Contain),
        )
        .child(
            div()
                .text_base()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.foreground)
                .text_center()
                .child("AI-powered desktop assistant across your software development lifecycle"),
        )
        .child(
            h_flex()
                .items_center()
                .gap_2()
                .px_3()
                .py_1p5()
                .rounded_full()
                .bg(theme.sidebar)
                .border_1()
                .border_color(theme.border)
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(Icon::new(LucideIcon::PanelLeftOpen).xsmall())
                .child("Select a tool from the sidebar on the left to get started."),
        );

    let copilot_value = match &copilot_auth {
        CopilotAuthStatus::Checking => h_flex()
            .items_center()
            .gap_2()
            .child(Spinner::new().xsmall())
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child("Checking..."),
            )
            .into_any_element(),
        CopilotAuthStatus::Connected(info) => {
            let text = match info.login.as_deref() {
                Some(login) => format!("Connected (@{login})"),
                None => "Connected".to_string(),
            };
            render_dot_value(green, text, theme.foreground)
        }
        CopilotAuthStatus::Disconnected { .. } => {
            render_dot_value(amber, "Disconnected".to_string(), theme.foreground)
        }
    };

    let status_card = v_flex()
        .w_full()
        .rounded(theme.radius_lg)
        .border_1()
        .border_color(theme.border)
        .bg(theme.sidebar)
        .child(
            div()
                .px_4()
                .py_2p5()
                .border_b_1()
                .border_color(theme.border)
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.muted_foreground)
                .child("STATUS"),
        )
        .child(render_status_row(
            LucideIcon::Bot,
            "GitHub Copilot",
            copilot_value,
            false,
            theme,
        ))
        .child(render_status_row(
            LucideIcon::Ticket,
            "Issue Tracker",
            render_service_value(issue_status, theme, green),
            true,
            theme,
        ))
        .child(render_status_row(
            LucideIcon::GitPullRequest,
            "Code",
            render_service_value(code_status, theme, green),
            true,
            theme,
        ))
        .child(render_status_row(
            LucideIcon::BookOpen,
            "Documentation",
            render_service_value(docs_status, theme, green),
            true,
            theme,
        ));

    let app_state_for_update = app_state.clone();
    let status_block = v_flex()
        .w_full()
        .max_w(px(480.))
        .gap_3()
        .when_some(update_banner, |col, banner| {
            let leading: AnyElement = if banner.is_spinning {
                Spinner::new().xsmall().into_any_element()
            } else {
                Icon::new(LucideIcon::Download)
                    .small()
                    .text_color(blue)
                    .into_any_element()
            };
            col.child(
                h_flex()
                    .id("landing-update-banner")
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .px_4()
                    .py_2p5()
                    .rounded(theme.radius_lg)
                    .border_1()
                    .border_color(blue.opacity(0.35))
                    .bg(hsla(217.0 / 360.0, 0.91, 0.60, 0.12))
                    .when(banner.clickable, |el| {
                        el.cursor_pointer()
                            .hover(|s| s.bg(hsla(217.0 / 360.0, 0.91, 0.60, 0.18)))
                            .on_click(move |_, window, cx| {
                                open_update_modal(app_state_for_update.clone(), window, cx);
                            })
                    })
                    .child(
                        h_flex().items_center().gap_2().child(leading).child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(blue)
                                .child(banner.label),
                        ),
                    )
                    .when(banner.clickable, |el| {
                        el.child(
                            h_flex()
                                .items_center()
                                .gap_1()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(blue)
                                .child("View")
                                .child(
                                    Icon::new(LucideIcon::ChevronRight)
                                        .xsmall()
                                        .text_color(blue),
                                ),
                        )
                    }),
            )
        })
        .child(status_card);

    div()
        .size_full()
        .overflow_y_scrollbar()
        .bg(theme.background)
        .px_8()
        .py_12()
        .child(
            v_flex()
                .w_full()
                .max_w(px(760.))
                .mx_auto()
                .items_center()
                .gap_8()
                .child(hero)
                .child(status_block),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::infrastructure::updater::UpdateReleaseInfo;

    fn sample_release(version: &str) -> UpdateReleaseInfo {
        UpdateReleaseInfo {
            version: version.to_string(),
            tag: format!("v{version}"),
            release_url: "https://github.com/thealternator89/stitch-rs/releases".to_string(),
            asset: None,
        }
    }

    #[test]
    fn resolves_service_connections_only_when_routed_and_configured() {
        let mut settings = AppSettings::default();
        assert_eq!(resolve_issue_tracker_status(&settings), None);
        assert_eq!(resolve_code_status(&settings), None);
        assert_eq!(resolve_documentation_status(&settings), None);

        // Routed without credentials stays unconfigured.
        settings.sources.issues = "azureDevOps".to_string();
        settings.sources.code = "github".to_string();
        settings.sources.docs = "atlassian".to_string();
        assert_eq!(resolve_issue_tracker_status(&settings), None);
        assert_eq!(resolve_code_status(&settings), None);
        assert_eq!(resolve_documentation_status(&settings), None);

        // Configured credentials resolve to the routed provider label.
        settings.connectors.azure_dev_ops.org = "my-org".to_string();
        settings.connectors.azure_dev_ops.pat = Some("azdo-pat".to_string());
        settings.connectors.github.token = Some("ghp_token".to_string());
        settings.connectors.atlassian.url = "https://example.atlassian.net".to_string();
        settings.connectors.atlassian.token = Some("conf-token".to_string());

        assert_eq!(
            resolve_issue_tracker_status(&settings),
            Some("Azure DevOps")
        );
        assert_eq!(resolve_code_status(&settings), Some("GitHub"));
        assert_eq!(
            resolve_documentation_status(&settings),
            Some("Atlassian Confluence")
        );
    }

    #[test]
    fn describes_update_banner_only_when_update_is_available_or_active() {
        assert_eq!(describe_update_banner(&UpdateStatus::Idle), None);
        assert_eq!(describe_update_banner(&UpdateStatus::Checking), None);
        assert_eq!(
            describe_update_banner(&UpdateStatus::UpToDate {
                checked_at: Utc::now()
            }),
            None
        );
        assert_eq!(
            describe_update_banner(&UpdateStatus::Disabled {
                reason: "dev".to_string()
            }),
            None
        );
        assert_eq!(
            describe_update_banner(&UpdateStatus::Error {
                message: "boom".to_string(),
                info: None,
                checked_at: Utc::now(),
            }),
            None
        );

        assert_eq!(
            describe_update_banner(&UpdateStatus::Available {
                info: sample_release("1.2.3"),
                can_auto_install: true,
            }),
            Some(UpdateBannerInfo {
                label: "Update v1.2.3 available".to_string(),
                is_spinning: false,
                clickable: true,
            })
        );

        assert_eq!(
            describe_update_banner(&UpdateStatus::Downloading {
                info: sample_release("1.2.3"),
                downloaded_bytes: 50,
                total_bytes: Some(200),
            }),
            Some(UpdateBannerInfo {
                label: "Downloading update v1.2.3 (25%)".to_string(),
                is_spinning: true,
                clickable: true,
            })
        );

        assert_eq!(
            describe_update_banner(&UpdateStatus::ReadyToInstall {
                info: sample_release("1.2.3"),
                installer_path: std::path::PathBuf::from("/tmp/installer"),
            }),
            Some(UpdateBannerInfo {
                label: "Update v1.2.3 ready to install".to_string(),
                is_spinning: false,
                clickable: true,
            })
        );

        assert_eq!(
            describe_update_banner(&UpdateStatus::Installing {
                info: sample_release("1.2.3"),
            }),
            Some(UpdateBannerInfo {
                label: "Installing update v1.2.3...".to_string(),
                is_spinning: true,
                clickable: false,
            })
        );
    }
}
