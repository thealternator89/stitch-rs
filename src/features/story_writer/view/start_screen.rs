use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Textarea;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, Theme, h_flex, v_flex,
};
use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div, hsla,
    prelude::FluentBuilder as _, px,
};

use crate::features::settings::SettingsTab;
use crate::infrastructure::providers::confluence::strip_html_for_preview;
use crate::types::{DocPageData, TicketData};
use crate::ui::components::{
    render_context_pill, render_inline_error_box, render_inline_success_box,
};

use super::StoryWriterView;

impl StoryWriterView {
    pub(super) fn render_fetched_feature_card(
        &self,
        feature: TicketData,
        theme: &Theme,
    ) -> impl IntoElement {
        let id_label = feature.id.unwrap_or_default();
        let preview = strip_html_for_preview(&feature.description);
        v_flex()
            .p_3p5()
            .gap_1p5()
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(theme.border)
            .bg(theme.background)
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1p5()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.muted_foreground)
                            .child(Icon::new(LucideIcon::Layers).xsmall())
                            .child("PARENT FEATURE"),
                    )
                    .when(!id_label.is_empty(), |row| {
                        row.child(
                            div()
                                .px_1p5()
                                .py_0p5()
                                .rounded(theme.radius)
                                .bg(theme.secondary)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .child(format!("#{id_label}")),
                        )
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.foreground)
                    .child(feature.title),
            )
            .when(!preview.is_empty(), |card| {
                card.child(
                    div()
                        .max_h(px(72.))
                        .overflow_y_scrollbar()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(preview),
                )
            })
    }

    pub(super) fn render_fetched_page_card(
        &self,
        page: DocPageData,
        theme: &Theme,
    ) -> impl IntoElement {
        let preview = strip_html_for_preview(&page.body);
        v_flex()
            .p_3p5()
            .gap_2()
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(theme.border)
            .bg(theme.background)
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1p5()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.muted_foreground)
                            .child(Icon::new(LucideIcon::FileText).xsmall())
                            .child("FETCHED PAGE"),
                    )
                    .child(
                        div()
                            .px_1p5()
                            .py_0p5()
                            .rounded(theme.radius)
                            .bg(theme.secondary)
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .child(format!("#{}", page.id)),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.foreground)
                    .child(page.title),
            )
            .child(
                div()
                    .max_h(px(180.))
                    .overflow_y_scrollbar()
                    .p_2p5()
                    .rounded(theme.radius)
                    .bg(theme.sidebar)
                    .border_1()
                    .border_color(theme.border)
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(if preview.is_empty() {
                        "(Page body is empty)".to_string()
                    } else {
                        preview
                    }),
            )
    }

    pub(super) fn render_start_screen(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let settings = &self.app_state.read(cx).settings;
        let docs_configured =
            settings.sources.docs == "atlassian" && settings.connectors.is_atlassian_configured();
        let issues_configured = match settings.sources.issues.as_str() {
            "azureDevOps" => settings.connectors.is_azure_configured(),
            "github" => settings.connectors.is_github_configured(),
            _ => false,
        };
        let issue_source_label = match settings.sources.issues.as_str() {
            "azureDevOps" => "Azure DevOps",
            "github" => "GitHub",
            _ => "Unconfigured",
        };
        let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);

        let app_state_for_warn = self.app_state.clone();
        let direct_page_id = self.selected_page_id.clone();
        let direct_feature_id = self.selected_feature_id.clone();
        let can_start = self.selected_page_id.is_some() && self.selected_feature_id.is_some();

        div()
            .size_full()
            .overflow_y_scrollbar()
            .p_8()
            .child(
                v_flex()
                    .w_full()
                    .max_w(px(680.))
                    .mx_auto()
                    .p_6()
                    .gap_5()
                    .rounded(theme.radius_lg)
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.sidebar)
                    .when(!docs_configured || !issues_configured, |col| {
                        let mut missing = Vec::new();
                        if !docs_configured {
                            missing.push("Atlassian Confluence");
                        }
                        if !issues_configured {
                            missing.push("Issues Tracker (Azure DevOps / GitHub)");
                        }
                        col.child(
                            v_flex()
                                .p_3()
                                .gap_2()
                                .rounded(theme.radius)
                                .border_1()
                                .border_color(amber.opacity(0.45))
                                .bg(amber.opacity(0.08))
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_1p5()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(amber)
                                        .child(Icon::new(LucideIcon::TriangleAlert).small())
                                        .child("Connector Setup Required"),
                                )
                                .child(div().text_xs().text_color(theme.foreground).child(format!(
                                    "Missing configuration for: {}.",
                                    missing.join(" & ")
                                )))
                                .child(
                                    Button::new("story-open-connectors")
                                        .small()
                                        .icon(Icon::new(LucideIcon::Plug).small())
                                        .label("Open Connectors Settings")
                                        .on_click(move |_, _, cx| {
                                            app_state_for_warn.update(cx, |state, cx| {
                                                state.navigate_to_settings_tab(
                                                    SettingsTab::Connectors,
                                                    cx,
                                                );
                                                cx.notify();
                                            });
                                        }),
                                ),
                        )
                    })
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(
                                h_flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.foreground)
                                            .child("Page Search (Confluence)"),
                                    )
                                    .when_some(direct_page_id, |row, page_id| {
                                        row.child(
                                            Button::new("fetch-page-preview")
                                                .ghost()
                                                .xsmall()
                                                .disabled(self.fetching_page || self.is_generating)
                                                .loading(self.fetching_page)
                                                .label("Fetch")
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.fetch_page_by_id(&page_id, window, cx);
                                                    },
                                                )),
                                        )
                                    }),
                            )
                            .child(self.page_search.clone()),
                    )
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(
                                h_flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.foreground)
                                            .child(format!(
                                                "Feature ID / Search ({issue_source_label})"
                                            )),
                                    )
                                    .when_some(direct_feature_id, |row, feature_id| {
                                        row.child(
                                            Button::new("fetch-feature-preview")
                                                .ghost()
                                                .xsmall()
                                                .disabled(
                                                    self.fetching_feature || self.is_generating,
                                                )
                                                .loading(self.fetching_feature)
                                                .label("Fetch")
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.fetch_feature_by_id(
                                                            &feature_id,
                                                            window,
                                                            cx,
                                                        );
                                                    },
                                                )),
                                        )
                                    }),
                            )
                            .child(self.feature_search.clone()),
                    )
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.foreground)
                                    .child("Additional Context (Optional)"),
                            )
                            .child(
                                Textarea::new(&self.additional_context_input)
                                    .h(px(110.))
                                    .disabled(self.is_generating),
                            ),
                    )
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.foreground)
                                    .child("Copilot Model"),
                            )
                            .child(self.model_dropdown.clone()),
                    )
                    .when_some(self.validation_error.clone(), |col, err| {
                        col.child(render_inline_error_box(err, cx))
                    })
                    .when_some(self.status_notice.clone(), |col, note| {
                        col.child(render_inline_success_box(note, cx))
                    })
                    .child(
                        Button::new("generate-stories")
                            .primary()
                            .w_full()
                            .disabled(!can_start)
                            .icon(Icon::new(LucideIcon::Sparkles).small())
                            .label("Generate Stories")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.handle_generate_stories(window, cx);
                            })),
                    )
                    .when_some(self.fetched_feature.clone(), |col, feature| {
                        col.child(self.render_fetched_feature_card(feature, &theme))
                    })
                    .when_some(self.fetched_page.clone(), |col, page| {
                        col.child(self.render_fetched_page_card(page, &theme))
                    }),
            )
            .into_any_element()
    }

    pub(super) fn render_context_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let page_id = self
            .fetched_page
            .as_ref()
            .map(|p| p.id.clone())
            .or_else(|| self.selected_page_id.clone());
        let feature_id = self
            .fetched_feature
            .as_ref()
            .and_then(|f| f.id.clone())
            .or_else(|| self.selected_feature_id.clone());
        let title_line = self
            .fetched_page
            .as_ref()
            .map(|p| p.title.clone())
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| {
                if self.fetching_page {
                    "Fetching Confluence page...".to_string()
                } else {
                    "Story Generation".to_string()
                }
            });
        let additional_context = self
            .additional_context_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let chevron = if self.context_expanded {
            LucideIcon::ChevronUp
        } else {
            LucideIcon::ChevronDown
        };

        v_flex()
            .w_full()
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .px_6()
                    .py_2p5()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(
                                h_flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2()
                                    .when_some(page_id, |row, id| {
                                        row.child(render_context_pill(
                                            LucideIcon::FileText,
                                            format!("Page #{id}"),
                                            false,
                                            cx,
                                        ))
                                    })
                                    .when_some(feature_id, |row, id| {
                                        row.child(render_context_pill(
                                            LucideIcon::Layers,
                                            format!("Feature #{id}"),
                                            true,
                                            cx,
                                        ))
                                    })
                                    .child(render_context_pill(
                                        LucideIcon::Cpu,
                                        self.selected_model.clone(),
                                        false,
                                        cx,
                                    )),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(title_line),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .flex_shrink_0()
                            .child(
                                Button::new("story-toggle-context")
                                    .ghost()
                                    .small()
                                    .icon(Icon::new(chevron).small())
                                    .label(if self.context_expanded {
                                        "Hide Details"
                                    } else {
                                        "Details"
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.context_expanded = !this.context_expanded;
                                        cx.notify();
                                    })),
                            )
                            .when(self.is_generating, |row| {
                                row.child(
                                    Button::new("cancel-stories")
                                        .danger()
                                        .small()
                                        .icon(Icon::new(LucideIcon::Square).small())
                                        .label("Cancel")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.cancel_generation(cx);
                                        })),
                                )
                            }),
                    ),
            )
            .when(self.context_expanded, |bar| {
                bar.child(
                    v_flex()
                        .gap_3()
                        .px_6()
                        .py_3()
                        .border_t_1()
                        .border_color(theme.border)
                        .bg(theme.background)
                        .when(!additional_context.is_empty(), |col| {
                            col.child(
                                v_flex()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.muted_foreground)
                                            .child("Additional Context"),
                                    )
                                    .child(
                                        div()
                                            .max_h(px(100.))
                                            .overflow_y_scrollbar()
                                            .p_2p5()
                                            .rounded(theme.radius)
                                            .border_1()
                                            .border_color(theme.border)
                                            .bg(theme.sidebar)
                                            .text_xs()
                                            .text_color(theme.foreground)
                                            .child(additional_context),
                                    ),
                            )
                        })
                        .child(if let Some(feature) = self.fetched_feature.clone() {
                            self.render_fetched_feature_card(feature, &theme)
                                .into_any_element()
                        } else {
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("Fetching parent feature...")
                                .into_any_element()
                        })
                        .child(if let Some(page) = self.fetched_page.clone() {
                            self.render_fetched_page_card(page, &theme)
                                .into_any_element()
                        } else {
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("Fetching Confluence page...")
                                .into_any_element()
                        }),
                )
            })
    }
}
