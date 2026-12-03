use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::{
    Context, FontWeight, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px,
};

use crate::types::TestCase;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TestCaseWriterStage {
    Idle,
    Workspace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PublishAction {
    Comment,
    Task,
}

#[derive(Debug, Clone)]
pub(super) struct TestCaseRow {
    pub(super) uid: usize,
    pub(super) data: TestCase,
}

#[derive(Clone)]
pub(super) struct DraggedTestCaseRow {
    pub(super) from_index: usize,
    pub(super) display_id: String,
    pub(super) summary: String,
}

pub(super) struct DragRowPreview {
    pub(super) display_id: String,
    pub(super) summary: String,
}

impl Render for DragRowPreview {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        h_flex()
            .items_center()
            .gap_2()
            .px_3()
            .py_2()
            .max_w(px(360.))
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.primary)
            .bg(theme.background)
            .shadow_md()
            .text_xs()
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.primary)
                    .child(self.display_id.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(theme.foreground)
                    .child(self.summary.clone()),
            )
    }
}
