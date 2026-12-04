use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div, hsla,
    prelude::FluentBuilder as _, px,
};

use crate::app_state::{refresh_copilot_status, sign_out_github, start_github_device_login};
use crate::infrastructure::constants::resolve_github_client_id;
use crate::types::CopilotAuthStatus;
use crate::ui::components::auth_modal::open_copilot_auth_modal;

use super::SettingsView;

impl SettingsView {
    pub(super) fn render_copilot_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let state = self.app_state.read(cx);
        let auth_status = state.copilot_auth.clone();
        let has_stored_oauth = state.has_stored_github_oauth_token;
        let client_id_configured = resolve_github_client_id().is_some();
        let models = state.copilot_models.clone();
        let models_loading = state.models_loading;
        let models_error = state.models_error.clone();
        let mono_font = theme.mono_font_family.clone();

        let is_checking = matches!(auth_status, CopilotAuthStatus::Checking);
        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);
        let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);

        let (dot_color, badge_label, auth_info, auth_error) = match &auth_status {
            CopilotAuthStatus::Checking => (None, "Checking Auth...".to_string(), None, None),
            CopilotAuthStatus::Connected(info) => {
                let label = info
                    .login
                    .as_deref()
                    .map(|l| format!("Connected (@{l})"))
                    .unwrap_or_else(|| "Connected".to_string());
                (Some(green), label, Some(info.clone()), None)
            }
            CopilotAuthStatus::Disconnected { info, error } => (
                Some(amber),
                "Disconnected".to_string(),
                info.clone(),
                error.clone(),
            ),
        };

        let app_state_for_auth = self.app_state.clone();
        let app_state_for_login = self.app_state.clone();
        let app_state_for_signout = self.app_state.clone();
        let app_state_for_models = self.app_state.clone();

        let metadata_row = |label: &'static str, value: String| {
            h_flex()
                .items_center()
                .justify_between()
                .py_1()
                .text_xs()
                .child(div().text_color(theme.muted_foreground).child(label))
                .child(
                    div()
                        .font_family(mono_font.clone())
                        .text_color(theme.foreground)
                        .child(value),
                )
        };

        v_flex()
            .gap_5()
            .max_w(px(820.))
            .child(
                v_flex()
                    .gap_0p5()
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("GitHub Copilot"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Manage GitHub sign-in, Copilot authentication status, default model selection, and available models."),
                    ),
            )
            // Card 1: Authentication Status
            .child(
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
                            .gap_3()
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("Authentication Status"),
                                    )
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap_1p5()
                                            .px_2()
                                            .py_0p5()
                                            .rounded(theme.radius)
                                            .bg(theme.secondary)
                                            .border_1()
                                            .border_color(theme.border)
                                            .when(is_checking, |this| {
                                                this.child(Spinner::new().xsmall())
                                            })
                                            .when_some(dot_color, |this, color| {
                                                this.child(div().size(px(8.)).rounded_full().bg(color))
                                            })
                                            .child(div().text_xs().child(badge_label)),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(if has_stored_oauth {
                                        Button::new("settings-github-signout")
                                            .ghost()
                                            .small()
                                            .disabled(is_checking)
                                            .label("Sign Out")
                                            .on_click(move |_, window, cx| {
                                                sign_out_github(
                                                    app_state_for_signout.clone(),
                                                    window,
                                                    cx,
                                                );
                                            })
                                            .into_any_element()
                                    } else {
                                        Button::new("settings-github-login")
                                            .primary()
                                            .small()
                                            .disabled(is_checking || !client_id_configured)
                                            .icon(Icon::new(LucideIcon::KeyRound).small())
                                            .label("Login with GitHub")
                                            .on_click(move |_, window, cx| {
                                                app_state_for_login.update(cx, |state, cx| {
                                                    state.auth_modal_open = true;
                                                    cx.notify();
                                                });
                                                open_copilot_auth_modal(
                                                    app_state_for_login.clone(),
                                                    window,
                                                    cx,
                                                );
                                                start_github_device_login(
                                                    app_state_for_login.clone(),
                                                    window,
                                                    cx,
                                                );
                                            })
                                            .into_any_element()
                                    })
                                    .child(
                                        Button::new("settings-check-auth")
                                            .ghost()
                                            .small()
                                            .disabled(is_checking)
                                            .loading(is_checking)
                                            .icon(Icon::new(LucideIcon::RefreshCw).small())
                                            .label("Check Auth Status")
                                            .on_click(move |_, window, cx| {
                                                refresh_copilot_status(
                                                    app_state_for_auth.clone(),
                                                    true,
                                                    false,
                                                    window,
                                                    cx,
                                                );
                                            }),
                                    ),
                            ),
                    )
                    .when_some(auth_info.clone(), |card, info| {
                        let has_meta = info.auth_source.is_some()
                            || info.login.is_some()
                            || info.auth_type.is_some()
                            || info.host.is_some()
                            || info.cli_version.is_some()
                            || info.protocol_version.is_some();
                        card.when(has_meta, |card| {
                            card.child(
                                v_flex()
                                    .p_3()
                                    .gap_1()
                                    .rounded(theme.radius)
                                    .bg(theme.background)
                                    .border_1()
                                    .border_color(theme.border)
                                    .when_some(info.auth_source, |list, source| {
                                        list.child(metadata_row(
                                            "Auth Source",
                                            source.label().to_string(),
                                        ))
                                    })
                                    .when_some(info.login.clone(), |list, login| {
                                        list.child(metadata_row("Account", format!("@{login}")))
                                    })
                                    .when_some(info.auth_type.clone(), |list, auth_type| {
                                        list.child(metadata_row("Auth Type", auth_type))
                                    })
                                    .when_some(info.host.clone(), |list, host| {
                                        list.child(metadata_row("Host", host))
                                    })
                                    .when_some(info.cli_version.clone(), |list, ver| {
                                        list.child(metadata_row("CLI Version", ver))
                                    })
                                    .when_some(info.protocol_version.clone(), |list, proto| {
                                        list.child(metadata_row("Protocol Version", proto))
                                    }),
                            )
                        })
                    })
                    .when(
                        !is_checking && matches!(auth_status, CopilotAuthStatus::Disconnected { .. }),
                        |card| {
                            let detail = auth_error.clone().or_else(|| {
                                auth_info.as_ref().and_then(|i| i.status_message.clone())
                            });
                            card.child(
                                v_flex()
                                    .p_3()
                                    .gap_1p5()
                                    .rounded(theme.radius)
                                    .bg(theme.background)
                                    .border_1()
                                    .border_color(theme.border)
                                    .when_some(detail, |box_el, msg| {
                                        box_el.child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.foreground)
                                                .child(msg),
                                        )
                                    })
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child("Click \"Login with GitHub\" above, or run `copilot auth signin` / `gh auth login` in your terminal and click Check Auth Status."),
                                    ),
                            )
                        },
                    ),
            )
            // Card 2: Default Model
            .child(
                v_flex()
                    .p_5()
                    .gap_4()
                    .rounded(theme.radius_lg)
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.sidebar)
                    .child(
                        v_flex()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Default Copilot Model"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("Used across Stitch tools unless overridden per tool run."),
                            )
                            .child(self.default_model_dropdown.clone()),
                    ),
            )
            // Card 3: Available Models Table
            .child(
                v_flex()
                    .p_5()
                    .gap_3()
                    .rounded(theme.radius_lg)
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.sidebar)
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("Available Models"),
                                    )
                                    .child(
                                        div()
                                            .px_2()
                                            .py_0p5()
                                            .rounded(theme.radius)
                                            .bg(theme.secondary)
                                            .border_1()
                                            .border_color(theme.border)
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child(models.len().to_string()),
                                    ),
                            )
                            .child(
                                Button::new("refresh-copilot-models")
                                    .ghost()
                                    .small()
                                    .disabled(models_loading)
                                    .loading(models_loading)
                                    .icon(Icon::new(LucideIcon::RefreshCw).small())
                                    .label("Refresh")
                                    .on_click(move |_, window, cx| {
                                        refresh_copilot_status(
                                            app_state_for_models.clone(),
                                            true,
                                            false,
                                            window,
                                            cx,
                                        );
                                    }),
                            ),
                    )
                    .child(if models_loading && models.is_empty() {
                        h_flex()
                            .py_6()
                            .justify_center()
                            .items_center()
                            .gap_2()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(Spinner::new().small())
                            .child("Loading available Copilot models...")
                            .into_any_element()
                    } else if models.is_empty() {
                        v_flex()
                            .py_6()
                            .gap_1()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("No models available.")
                            .when_some(models_error, |col, err| {
                                col.child(div().text_color(amber).child(err))
                            })
                            .into_any_element()
                    } else {
                        v_flex()
                            .rounded(theme.radius)
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.background)
                            .overflow_hidden()
                            .child(
                                h_flex()
                                    .px_3()
                                    .py_2()
                                    .bg(theme.secondary)
                                    .border_b_1()
                                    .border_color(theme.border)
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.muted_foreground)
                                    .child(div().w(px(240.)).child("Name"))
                                    .child(div().flex_1().min_w_0().child("Model Key / ID"))
                                    .child(div().w(px(120.)).text_right().child("Multiplier")),
                            )
                            .children(models.iter().enumerate().map(|(idx, model)| {
                                h_flex()
                                    .px_3()
                                    .py_2()
                                    .items_center()
                                    .text_xs()
                                    .when(idx > 0, |row| {
                                        row.border_t_1().border_color(theme.border)
                                    })
                                    .child(
                                        div()
                                            .w(px(240.))
                                            .pr_2()
                                            .font_weight(FontWeight::MEDIUM)
                                            .truncate()
                                            .child(model.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .pr_2()
                                            .font_family(mono_font.clone())
                                            .text_color(theme.muted_foreground)
                                            .truncate()
                                            .child(model.id.clone()),
                                    )
                                    .child(
                                        h_flex().w(px(120.)).justify_end().child(
                                            div()
                                                .px_2()
                                                .py_0p5()
                                                .rounded(theme.radius)
                                                .bg(theme.secondary)
                                                .border_1()
                                                .border_color(theme.border)
                                                .font_family(mono_font.clone())
                                                .child(model.multiplier_label()),
                                        ),
                                    )
                            }))
                            .into_any_element()
                    }),
            )
    }
}
