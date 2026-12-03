use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, Theme, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, FontWeight, Hsla, IntoElement, ParentElement as _, SharedString,
    Styled as _, div, hsla, prelude::FluentBuilder as _, px,
};

use crate::ui::components::MarkdownView;

use super::StoryWriterView;
use super::state::{StoryCardEditor, StoryCardItem, StoryCardStatus};

impl StoryWriterView {
    pub(super) fn render_right_pane(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let total = self.stories.len();
        let created_count = self
            .stories
            .iter()
            .filter(|s| s.status == StoryCardStatus::Created)
            .count();
        let discarded_count = self
            .stories
            .iter()
            .filter(|s| s.status == StoryCardStatus::Discarded)
            .count();
        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);

        let usage_summary = self.generation_usage.as_ref().and_then(|u| {
            if u.input_tokens == 0 && u.output_tokens == 0 {
                return None;
            }
            let model_suffix = u
                .model
                .as_deref()
                .map(|m| format!(" • {m}"))
                .unwrap_or_default();
            Some(format!(
                "{} in / {} out{model_suffix}",
                u.input_tokens, u.output_tokens
            ))
        });

        let mut cards: Vec<AnyElement> = Vec::with_capacity(self.stories.len());
        for item in &self.stories {
            cards.push(self.render_story_card(item, &theme, cx));
        }

        v_flex()
            .size_full()
            .bg(theme.background)
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .px_6()
                    .py_3()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(Icon::new(LucideIcon::ClipboardList).small())
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Generated Stories"),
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
                                    .child(total.to_string()),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .when_some(usage_summary, |row, summary| {
                                row.child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(summary),
                                )
                            })
                            .when(created_count > 0, |row| {
                                row.child(
                                    div()
                                        .px_2()
                                        .py_0p5()
                                        .rounded(theme.radius)
                                        .border_1()
                                        .border_color(green.opacity(0.4))
                                        .bg(green.opacity(0.1))
                                        .text_xs()
                                        .text_color(green)
                                        .child(format!("{created_count} created")),
                                )
                            })
                            .when(discarded_count > 0, |row| {
                                row.child(
                                    div()
                                        .px_2()
                                        .py_0p5()
                                        .rounded(theme.radius)
                                        .bg(theme.secondary)
                                        .border_1()
                                        .border_color(theme.border)
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(format!("{discarded_count} discarded")),
                                )
                            }),
                    ),
            )
            .child(
                div().flex_1().min_h_0().w_full().overflow_hidden().child(
                    if self.stories.is_empty() && self.is_generating {
                        v_flex()
                            .size_full()
                            .p_8()
                            .items_center()
                            .justify_center()
                            .gap_3()
                            .child(Spinner::new().large().color(theme.primary))
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(if self.fetching_page || self.fetching_feature {
                                        "Fetching Confluence Page & Feature..."
                                    } else {
                                        "Asking Copilot to write user stories..."
                                    }),
                            )
                            .child(
                                div()
                                    .max_w(px(440.))
                                    .text_center()
                                    .text_sm()
                                    .text_color(theme.muted_foreground)
                                    .child("Stories will stream in as structured cards as Copilot produces them."),
                            )
                            .into_any_element()
                    } else if self.stories.is_empty() {
                        div().into_any_element()
                    } else {
                        v_flex()
                            .size_full()
                            .overflow_y_scrollbar()
                            .p_6()
                            .gap_4()
                            .children(cards)
                            .when(self.is_generating, |col| {
                                col.child(
                                    h_flex()
                                        .p_4()
                                        .items_center()
                                        .gap_2p5()
                                        .rounded(theme.radius_lg)
                                        .border_1()
                                        .border_color(theme.border)
                                        .bg(theme.sidebar)
                                        .child(Spinner::new().small().color(theme.primary))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.muted_foreground)
                                                .child("Generating next story..."),
                                        ),
                                )
                            })
                            .into_any_element()
                    },
                ),
            )
    }

    fn render_story_card(
        &self,
        item: &StoryCardItem,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let card_id = item.id;
        let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);
        let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);
        let is_created = item.status == StoryCardStatus::Created;
        let is_discarded = item.status == StoryCardStatus::Discarded;
        let created_label = match self.created_ticket_ids.get(&card_id) {
            Some(id) => format!("Created (#{id})"),
            None => "Created".to_string(),
        };
        let card_error = self.card_errors.get(&card_id).cloned();

        if item.collapsed {
            return h_flex()
                .p_3()
                .items_center()
                .justify_between()
                .gap_3()
                .rounded(theme.radius_lg)
                .border_1()
                .border_color(theme.border)
                .bg(theme.sidebar)
                .when(is_discarded, |row| row.opacity(0.72))
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap_2()
                        .child(
                            Icon::new(LucideIcon::Book)
                                .small()
                                .text_color(theme.muted_foreground),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .truncate()
                                .child(item.story.title.clone()),
                        )
                        .when(is_created, |row| {
                            row.child(render_status_pill(created_label.clone(), green, theme))
                        })
                        .when(is_discarded, |row| {
                            row.child(render_status_pill(
                                "Discarded",
                                theme.muted_foreground,
                                theme,
                            ))
                        })
                        .when(item.edited, |row| {
                            row.child(render_status_pill("Edited", amber, theme))
                        }),
                )
                .child(
                    Button::new(("story-expand", card_id))
                        .ghost()
                        .small()
                        .icon(Icon::new(LucideIcon::ChevronDown).small())
                        .label("Expand")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_collapse(card_id, cx);
                        })),
                )
                .into_any_element();
        }

        let card_border = if is_created {
            green.opacity(0.5)
        } else {
            theme.border
        };

        v_flex()
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(card_border)
            .bg(theme.background)
            .overflow_hidden()
            .when(is_discarded, |card| card.opacity(0.75))
            .child(
                h_flex()
                    .px_4()
                    .py_3()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .bg(theme.sidebar)
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .gap_2()
                            .child(
                                Icon::new(LucideIcon::Book)
                                    .small()
                                    .text_color(if is_created {
                                        green
                                    } else {
                                        theme.primary
                                    }),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(item.story.title.clone()),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .when(is_created, |row| {
                                row.child(render_status_pill(created_label.clone(), green, theme))
                            })
                            .when(is_discarded, |row| {
                                row.child(render_status_pill(
                                    "Discarded",
                                    theme.muted_foreground,
                                    theme,
                                ))
                            })
                            .when(item.edited, |row| {
                                row.child(render_status_pill("Edited", amber, theme))
                            })
                            .child(
                                Button::new(("story-collapse", card_id))
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(LucideIcon::ChevronUp).small())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.toggle_collapse(card_id, cx);
                                    })),
                            ),
                    ),
            )
            .child(if let Some(editor) = &item.editing {
                self.render_story_card_editor(card_id, editor, theme, cx)
            } else {
                self.render_story_card_body(item, card_error, theme, cx)
            })
            .into_any_element()
    }

    fn render_story_card_editor(
        &self,
        card_id: usize,
        editor: &StoryCardEditor,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        v_flex()
            .p_4()
            .gap_3()
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.muted_foreground)
                            .child("TITLE"),
                    )
                    .child(Input::new(&editor.title_input)),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.muted_foreground)
                            .child("DESCRIPTION"),
                    )
                    .child(Textarea::new(&editor.description_input).h(px(120.))),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.muted_foreground)
                            .child("ACCEPTANCE CRITERIA (MARKDOWN)"),
                    )
                    .child(Textarea::new(&editor.ac_input).h(px(120.))),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.muted_foreground)
                            .child("NOTES (OPTIONAL)"),
                    )
                    .child(Textarea::new(&editor.notes_input).h(px(76.))),
            )
            .child(
                h_flex()
                    .pt_2()
                    .justify_end()
                    .gap_2()
                    .border_t_1()
                    .border_color(theme.border)
                    .child(
                        Button::new(("story-edit-cancel", card_id))
                            .ghost()
                            .small()
                            .label("Cancel")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.cancel_edit(card_id, cx);
                            })),
                    )
                    .child(
                        Button::new(("story-edit-save", card_id))
                            .primary()
                            .small()
                            .icon(Icon::new(LucideIcon::Save).small())
                            .label("Save Changes")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.save_edit(card_id, cx);
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_story_card_body(
        &self,
        item: &StoryCardItem,
        card_error: Option<String>,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let card_id = item.id;
        let red = hsla(0.0, 0.78, 0.55, 1.0);
        let is_created = item.status == StoryCardStatus::Created;
        let is_creating = item.status == StoryCardStatus::Creating;
        let is_discarded = item.status == StoryCardStatus::Discarded;
        let notes = item
            .story
            .notes
            .as_deref()
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(str::to_string);

        v_flex()
            .p_4()
            .gap_4()
            .child(
                v_flex()
                    .gap_1p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.muted_foreground)
                            .child("DESCRIPTION"),
                    )
                    .child(v_flex().gap_2().text_sm().children(
                        item.story.description.split("\n\n").map(|para| {
                            div().text_color(theme.foreground).child(para.to_string())
                        }),
                    )),
            )
            .child(
                v_flex()
                    .gap_1p5()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.muted_foreground)
                            .child("ACCEPTANCE CRITERIA"),
                    )
                    .child(
                        div()
                            .p_3()
                            .rounded(theme.radius)
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.sidebar)
                            .child(
                                MarkdownView::new(
                                    ("story-ac", card_id),
                                    item.story.acceptance_criteria.clone(),
                                )
                                .selectable(true),
                            ),
                    ),
            )
            .when_some(notes, |col, note_text| {
                col.child(
                    v_flex()
                        .gap_1p5()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.muted_foreground)
                                .child("NOTES"),
                        )
                        .child(
                            div()
                                .p_2p5()
                                .rounded(theme.radius)
                                .border_1()
                                .border_color(theme.border)
                                .bg(theme.sidebar)
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(note_text),
                        ),
                )
            })
            .when_some(card_error, |col, err| {
                col.child(
                    h_flex()
                        .p_2p5()
                        .gap_2()
                        .items_start()
                        .rounded(theme.radius)
                        .border_1()
                        .border_color(red.opacity(0.4))
                        .bg(red.opacity(0.08))
                        .text_xs()
                        .text_color(red)
                        .child(Icon::new(LucideIcon::CircleAlert).small())
                        .child(div().flex_1().child(err)),
                )
            })
            .child(
                h_flex()
                    .pt_3()
                    .justify_between()
                    .items_center()
                    .border_t_1()
                    .border_color(theme.border)
                    .child(
                        Button::new(("story-edit", card_id))
                            .ghost()
                            .small()
                            .disabled(is_created || is_creating)
                            .icon(Icon::new(LucideIcon::Pencil).small())
                            .label("Edit")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.start_edit(card_id, window, cx);
                            })),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new(("story-discard", card_id))
                                    .ghost()
                                    .small()
                                    .disabled(is_created || is_creating || is_discarded)
                                    .icon(Icon::new(LucideIcon::Trash).small())
                                    .label("Discard")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.discard_story(card_id, cx);
                                    })),
                            )
                            .child(
                                Button::new(("story-create", card_id))
                                    .primary()
                                    .small()
                                    .disabled(is_created || is_creating)
                                    .loading(is_creating)
                                    .icon(
                                        Icon::new(if is_created {
                                            LucideIcon::Check
                                        } else {
                                            LucideIcon::Plus
                                        })
                                        .small(),
                                    )
                                    .label(if is_creating {
                                        "Creating..."
                                    } else if is_created {
                                        "Created"
                                    } else {
                                        "Create Story"
                                    })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.create_story(card_id, window, cx);
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }
}

fn render_status_pill(
    label: impl Into<SharedString>,
    color: Hsla,
    theme: &Theme,
) -> impl IntoElement {
    div()
        .px_2()
        .py_0p5()
        .rounded(theme.radius)
        .border_1()
        .border_color(color.opacity(0.4))
        .bg(color.opacity(0.1))
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .child(label.into())
}
