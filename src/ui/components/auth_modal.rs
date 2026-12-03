use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, Size, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::{
    App, ClipboardItem, Entity, FontWeight, ParentElement as _, Styled as _, Window, div, hsla,
    prelude::FluentBuilder as _, px,
};

use crate::app_state::{AppState, refresh_copilot_status, start_github_device_login};
use crate::features::settings::SettingsTab;
use crate::infrastructure::constants::resolve_github_client_id;
use crate::types::{CopilotAuthStatus, GitHubLoginState};

/// Displays a dismissible modal when startup detects unauthenticated GitHub Copilot
/// or when the user initiates GitHub OAuth Device Flow sign-in.
pub fn open_copilot_auth_modal(app_state: Entity<AppState>, window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, move |dialog, _window, cx| {
        let state = app_state.read(cx);
        let auth_status = state.copilot_auth.clone();
        let login_state = state.github_login_state.clone();
        let client_id_configured = resolve_github_client_id().is_some();
        let is_checking = matches!(auth_status, CopilotAuthStatus::Checking);
        let is_verifying = matches!(login_state, GitHubLoginState::Verifying);
        let is_polling = matches!(
            login_state,
            GitHubLoginState::RequestingCode | GitHubLoginState::AwaitingAuthorization { .. }
        );
        let theme = cx.theme();
        let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);
        let red = hsla(0.0, 0.78, 0.55, 1.0);
        let red_bg = hsla(0.0, 0.78, 0.55, 0.10);
        let mono_font = theme.mono_font_family.clone();

        let status_detail = match &auth_status {
            CopilotAuthStatus::Disconnected { info, error } => error
                .clone()
                .or_else(|| info.as_ref().and_then(|i| i.status_message.clone())),
            _ => None,
        };

        let app_state_for_close = app_state.clone();
        let app_state_for_settings = app_state.clone();
        let app_state_for_cancel = app_state.clone();
        let app_state_for_cancel_flow = app_state.clone();
        let app_state_for_recheck = app_state.clone();
        let app_state_for_login = app_state.clone();
        let app_state_for_copy = app_state.clone();

        let mut body = v_flex()
            .gap_3()
            .text_sm()
            .text_color(theme.foreground)
            .child(
                div()
                    .text_color(theme.muted_foreground)
                    .child("Stitch requires an authenticated GitHub Copilot session to inspect codebases and generate AI outputs."),
            );

        match &login_state {
            GitHubLoginState::Idle | GitHubLoginState::Failed(_) => {
                if let GitHubLoginState::Failed(err) = &login_state {
                    body = body.child(
                        h_flex()
                            .p_2p5()
                            .gap_2()
                            .items_start()
                            .rounded(theme.radius)
                            .border_1()
                            .border_color(red)
                            .bg(red_bg)
                            .text_xs()
                            .text_color(red)
                            .child(Icon::new(LucideIcon::CircleAlert).small().text_color(red))
                            .child(div().flex_1().min_w_0().child(err.clone())),
                    );
                } else if let Some(detail) = status_detail {
                    body = body.child(
                        div()
                            .p_2p5()
                            .rounded(theme.radius)
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.secondary)
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(detail),
                    );
                }

                body = body.child(
                    v_flex()
                        .p_3()
                        .gap_2()
                        .rounded(theme.radius)
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.sidebar)
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("Option 1: Sign in with GitHub (Recommended)"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("Click \"Login with GitHub\" below to authorize Stitch in your browser and store your token securely in your OS Keychain."),
                        )
                        .when(!client_id_configured, |col| {
                            col.child(
                                div()
                                    .text_xs()
                                    .text_color(amber)
                                    .child("GitHub OAuth Client ID is not configured (set GITHUB_OAUTH_CLIENT_ID or STITCH_GITHUB_CLIENT_ID)."),
                            )
                        })
                        .child(
                            div()
                                .pt_1()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("Option 2: Sign in via CLI"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("Run one of the following commands in your terminal, then click Retry:"),
                        )
                        .child(
                            v_flex()
                                .p_2()
                                .gap_1()
                                .rounded(theme.radius)
                                .bg(theme.background)
                                .border_1()
                                .border_color(theme.border)
                                .font_family(mono_font.clone())
                                .text_xs()
                                .child("copilot auth signin")
                                .child("gh auth login"),
                        ),
                );
            }
            GitHubLoginState::RequestingCode => {
                body = body.child(
                    h_flex()
                        .p_4()
                        .gap_2p5()
                        .items_center()
                        .justify_center()
                        .rounded(theme.radius)
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.sidebar)
                        .child(Spinner::new().small())
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("Contacting GitHub to start sign-in..."),
                        ),
                );
            }
            GitHubLoginState::AwaitingAuthorization {
                user_code,
                verification_uri,
                copied,
                ..
            } => {
                let code_for_copy = user_code.clone();
                let code_for_copy_and_open = user_code.clone();
                let uri_for_open = verification_uri.clone();
                let app_state_for_copy_and_open = app_state.clone();
                let is_copied = *copied;

                body = body.child(
                    v_flex()
                        .p_3p5()
                        .gap_3()
                        .rounded(theme.radius)
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.sidebar)
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("Enter this one-time code on GitHub to authorize Stitch:"),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .p_3()
                                .rounded(theme.radius)
                                .bg(theme.background)
                                .border_1()
                                .border_color(theme.border)
                                .child(
                                    div()
                                        .font_family(mono_font.clone())
                                        .text_lg()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme.foreground)
                                        .child(user_code.clone()),
                                )
                                .child(
                                    Button::new("auth-modal-copy-code")
                                        .ghost()
                                        .small()
                                        .icon(
                                            Icon::new(if is_copied {
                                                LucideIcon::Check
                                            } else {
                                                LucideIcon::Copy
                                            })
                                            .small(),
                                        )
                                        .label(if is_copied { "Copied" } else { "Copy Code" })
                                        .on_click(move |_, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                code_for_copy.clone(),
                                            ));
                                            app_state_for_copy.update(cx, |state, cx| {
                                                if let GitHubLoginState::AwaitingAuthorization {
                                                    copied,
                                                    ..
                                                } = &mut state.github_login_state
                                                {
                                                    *copied = true;
                                                }
                                                cx.notify();
                                            });
                                        }),
                                ),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(mono_font.clone())
                                        .text_color(theme.muted_foreground)
                                        .truncate()
                                        .child(verification_uri.clone()),
                                )
                                .child(
                                    Button::new("auth-modal-copy-and-open")
                                        .primary()
                                        .small()
                                        .icon(Icon::new(LucideIcon::ExternalLink).small())
                                        .label("Copy & Open Browser")
                                        .on_click(move |_, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                code_for_copy_and_open.clone(),
                                            ));
                                            app_state_for_copy_and_open.update(cx, |state, cx| {
                                                if let GitHubLoginState::AwaitingAuthorization {
                                                    copied,
                                                    ..
                                                } = &mut state.github_login_state
                                                {
                                                    *copied = true;
                                                }
                                                cx.notify();
                                            });
                                            cx.open_url(&uri_for_open);
                                        }),
                                ),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .pt_1()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(Spinner::new().xsmall())
                                .child("Waiting for authorization in your browser..."),
                        ),
                );
            }
            GitHubLoginState::Verifying => {
                body = body.child(
                    h_flex()
                        .p_4()
                        .gap_2p5()
                        .items_center()
                        .justify_center()
                        .rounded(theme.radius)
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.sidebar)
                        .child(Spinner::new().small())
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("Signed in to GitHub. Verifying GitHub Copilot access..."),
                        ),
                );
            }
        }

        let right_buttons = if is_polling {
            h_flex()
                .gap_2()
                .child(
                    Button::new("auth-modal-cancel-login")
                        .ghost()
                        .label("Cancel")
                        .on_click(move |_, _, cx| {
                            app_state_for_cancel_flow.update(cx, |state, cx| {
                                state.cancel_github_login();
                                cx.notify();
                            });
                        }),
                )
                .child(
                    Button::new("auth-modal-close")
                        .ghost()
                        .label("Close")
                        .on_click(move |_, window, cx| {
                            app_state_for_cancel.update(cx, |state, cx| {
                                state.cancel_github_login();
                                state.auth_modal_open = false;
                                cx.notify();
                            });
                            window.close_dialog(cx);
                        }),
                )
        } else {
            h_flex()
                .gap_2()
                .child(
                    Button::new("auth-modal-close")
                        .ghost()
                        .label("Close")
                        .on_click(move |_, window, cx| {
                            app_state_for_cancel.update(cx, |state, cx| {
                                state.cancel_github_login();
                                state.auth_modal_open = false;
                                cx.notify();
                            });
                            window.close_dialog(cx);
                        }),
                )
                .child(
                    Button::new("auth-modal-retry")
                        .ghost()
                        .disabled(is_checking || is_verifying)
                        .loading(is_checking || is_verifying)
                        .icon(Icon::new(LucideIcon::RefreshCw).small())
                        .label(if is_checking || is_verifying {
                            "Checking..."
                        } else {
                            "Retry"
                        })
                        .on_click(move |_, window, cx| {
                            app_state_for_recheck.update(cx, |state, cx| {
                                state.cancel_github_login();
                                cx.notify();
                            });
                            refresh_copilot_status(
                                app_state_for_recheck.clone(),
                                true,
                                false,
                                window,
                                cx,
                            );
                        }),
                )
                .child(
                    Button::new("auth-modal-login-github")
                        .primary()
                        .disabled(is_checking || is_verifying || !client_id_configured)
                        .icon(Icon::new(LucideIcon::KeyRound).small())
                        .label("Login with GitHub")
                        .on_click(move |_, window, cx| {
                            start_github_device_login(app_state_for_login.clone(), window, cx);
                        }),
                )
        };

        dialog
            .w(px(540.))
            .overlay_closable(true)
            .close_button(true)
            .on_close(move |_, _, cx| {
                app_state_for_close.update(cx, |state, _| {
                    state.cancel_github_login();
                    state.auth_modal_open = false;
                });
            })
            .title(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Icon::new(LucideIcon::TriangleAlert)
                            .with_size(Size::Medium)
                            .text_color(amber),
                    )
                    .child("GitHub Copilot Authentication Required"),
            )
            .child(body)
            .footer(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(
                        Button::new("auth-modal-open-settings")
                            .ghost()
                            .icon(Icon::new(LucideIcon::Settings).small())
                            .label("Open Settings")
                            .on_click(move |_, window, cx| {
                                app_state_for_settings.update(cx, |state, cx| {
                                    state.cancel_github_login();
                                    state.auth_modal_open = false;
                                    state.navigate_to_settings_tab(SettingsTab::Copilot, cx);
                                    cx.notify();
                                });
                                window.close_dialog(cx);
                            }),
                    )
                    .child(right_buttons),
            )
    });
}
