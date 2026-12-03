use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex,
};
use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div, hsla,
    prelude::FluentBuilder as _, px,
};

use crate::ui::components::render_inline_error_box;

use super::CodeExplainerView;

impl CodeExplainerView {
    pub(super) fn render_start_screen(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let worktree_enabled = self.app_state.read(cx).settings.git_worktree_enabled;
        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);
        let can_start = !self.request_input.read(cx).value().trim().is_empty()
            && !self.repo_path_input.read(cx).value().trim().is_empty();

        let label = |text: &'static str| {
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.foreground)
                .child(text)
        };
        let hint = |text: &'static str| {
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(text)
        };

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
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(label("Project Directory"))
                            .child(
                                h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .child(Input::new(&self.repo_path_input)),
                                    )
                                    .child(
                                        Button::new("explain-browse-repo")
                                            .small()
                                            .icon(Icon::new(LucideIcon::FolderOpen).small())
                                            .label("Browse")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.browse_repo_dir(window, cx);
                                            })),
                                    ),
                            )
                            .child(hint(
                                "Copilot gets read-only access to this folder to investigate the code.",
                            )),
                    )
                    .when(worktree_enabled, |col| {
                        col.child(
                            v_flex()
                                .gap_1p5()
                                .child(label("Git Branch (Optional)"))
                                .child(Input::new(&self.branch_input))
                                .child(hint(
                                    "If set, the branch is checked out in an isolated worktree. Leave blank to read the working copy as-is.",
                                )),
                        )
                    })
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(label("What should be explained?"))
                            .child(Textarea::new(&self.request_input).h(px(180.)))
                            .child(hint(
                                "Describe the feature or area in your own words. Tip: mention entry points (files, functions, endpoints, UI screens), key terms, and what you care about (e.g. calculations, data flow).",
                            )),
                    )
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(label("Copilot Model"))
                            .child(self.model_dropdown.clone()),
                    )
                    .when_some(self.validation_error.clone(), |col, err| {
                        col.child(render_inline_error_box(err, cx))
                    })
                    .when_some(self.status_notice.clone(), |col, note| {
                        col.child(
                            h_flex()
                                .p_3()
                                .gap_2()
                                .items_start()
                                .rounded(theme.radius)
                                .border_1()
                                .border_color(green.opacity(0.4))
                                .bg(green.opacity(0.08))
                                .text_xs()
                                .text_color(green)
                                .child(Icon::new(LucideIcon::Info).small())
                                .child(div().flex_1().child(note)),
                        )
                    })
                    .child(
                        Button::new("explain-start")
                            .primary()
                            .w_full()
                            .disabled(!can_start)
                            .icon(Icon::new(LucideIcon::Rocket).small())
                            .label("Start Investigation")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.handle_start(window, cx);
                            })),
                    ),
            )
            .into_any_element()
    }
}
