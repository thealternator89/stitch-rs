use gpui_kit::component::input::{InputState, TextareaState};
use gpui_kit::{AppContext as _, Context, Window};

use crate::app_state::ActiveView;
use crate::features::story_writer::service::{
    self, StoryGenerationRequest, StoryGenerationStreamEvent,
};
use crate::infrastructure::notifications::NotificationService;
use crate::infrastructure::providers::{
    build_documentation_provider, build_issue_tracker_provider,
};
use crate::infrastructure::runtime::spawn_tokio;
use crate::types::{StoryData, TicketData};
use crate::ui::components::open_timeout_modal;

use super::StoryWriterView;
use super::state::{StoryCardEditor, StoryCardStatus, StoryWriterStage, upsert_story_in_list};

impl StoryWriterView {
    pub fn upsert_story(&mut self, story: StoryData, cx: &mut Context<Self>) {
        upsert_story_in_list(&mut self.stories, &mut self.next_story_id, story);
        cx.notify();
    }

    pub(super) fn handle_generate_stories(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_generating {
            return;
        }

        let Some(page_id) = self
            .selected_page_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
        else {
            self.validation_error =
                Some("Please search for a Confluence page or enter a numeric Page ID.".to_string());
            cx.notify();
            return;
        };

        let Some(feature_id) = self
            .selected_feature_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
        else {
            self.validation_error =
                Some("Please search for a parent Feature or enter a Feature ID.".to_string());
            cx.notify();
            return;
        };

        let additional_context = self.additional_context_input.read(cx).value().to_string();
        let model_override = self.selected_model.clone();
        let (copilot, settings) = {
            let state = self.app_state.read(cx);
            (state.copilot_service.clone(), state.settings.clone())
        };

        self.validation_error = None;
        self.status_notice = None;
        self.stage = StoryWriterStage::Workspace;
        self.context_expanded = false;
        self.stories.clear();
        self.card_errors.clear();
        self.created_ticket_ids.clear();
        self.generation_usage = None;
        self.last_db_session_id = None;
        self.is_generating = true;
        self.fetching_page = true;
        self.fetching_feature = true;
        self.generation_id = self.generation_id.wrapping_add(1);
        self.page_fetch_gen = self.page_fetch_gen.wrapping_add(1);
        self.feature_fetch_gen = self.feature_fetch_gen.wrapping_add(1);
        let run_gen = self.generation_id;
        let page_gen = self.page_fetch_gen;
        let feature_gen = self.feature_fetch_gen;

        self.page_search
            .update(cx, |input, cx| input.set_disabled(true, cx));
        self.feature_search
            .update(cx, |input, cx| input.set_disabled(true, cx));

        self.app_state.update(cx, |state, cx| {
            state.set_task_status(
                ActiveView::StoryWriter,
                Some("Fetching Confluence page & parent Feature...".to_string()),
            );
            cx.notify();
        });
        cx.notify();

        let view = cx.entity();
        let app_state = self.app_state.clone();

        window
            .spawn(cx, async move |cx| {
                let settings_for_fetch = settings.clone();
                let res = spawn_tokio(async move {
                    let doc_provider = build_documentation_provider(&settings_for_fetch)?;
                    let issue_provider = build_issue_tracker_provider(&settings_for_fetch)?;
                    let (page_res, feature_res) = tokio::join!(
                        doc_provider.fetch_page(&page_id),
                        issue_provider.fetch_ticket(&feature_id)
                    );
                    Ok::<_, anyhow::Error>((page_res?, feature_res?))
                })
                .await;

                let fetched_pair = match res {
                    Ok(Ok(pair)) => pair,
                    Ok(Err(err)) | Err(err) => {
                        let msg = err.to_string();
                        let _ = cx.update(|_, cx| {
                            view.update(cx, |this, cx| {
                                if this.generation_id != run_gen {
                                    return;
                                }
                                this.finish_generation_ui(page_gen, feature_gen, cx);
                                if this.stories.is_empty() {
                                    this.stage = StoryWriterStage::Idle;
                                    this.context_expanded = false;
                                }
                                this.validation_error = Some(msg);
                                cx.notify();
                            });
                        });
                        return;
                    }
                };

                let (page, feature) = fetched_pair;
                let mut rx_opt = None;
                let _ = cx.update(|_, cx| {
                    view.update(cx, |this, cx| {
                        if this.generation_id != run_gen {
                            return;
                        }
                        if this.page_fetch_gen == page_gen {
                            this.fetching_page = false;
                        }
                        if this.feature_fetch_gen == feature_gen {
                            this.fetching_feature = false;
                        }
                        this.page_search_cache.insert(page.id.clone(), page.clone());
                        if let Some(id) = feature.id.clone() {
                            this.feature_search_cache.insert(id, feature.clone());
                        }
                        this.fetched_page = Some(page.clone());
                        this.fetched_feature = Some(feature);

                        app_state.update(cx, |state, cx| {
                            state.set_task_status(
                                ActiveView::StoryWriter,
                                Some("Generating stories with Copilot...".to_string()),
                            );
                            cx.notify();
                        });

                        let (handle, rx) = service::generate_stories(
                            copilot,
                            StoryGenerationRequest {
                                page_data: page,
                                additional_context,
                                model_override,
                                settings,
                            },
                        );
                        this.active_handle = Some(handle);
                        rx_opt = Some(rx);
                        cx.notify();
                    });
                });

                let Some(mut rx) = rx_opt else {
                    return;
                };

                while let Some(event) = rx.recv().await {
                    let _ = cx.update(|window, cx| {
                        let mut open_timeout_secs: Option<u64> = None;

                        view.update(cx, |this, cx| {
                            if this.generation_id != run_gen {
                                return;
                            }
                            match event {
                                StoryGenerationStreamEvent::Story(story) => {
                                    this.upsert_story(story, cx);
                                    let count = this.stories.len();
                                    app_state.update(cx, |state, cx| {
                                        state.set_task_status(
                                            ActiveView::StoryWriter,
                                            Some(format!(
                                                "Generating stories ({count} drafted)..."
                                            )),
                                        );
                                        cx.notify();
                                    });
                                }
                                StoryGenerationStreamEvent::Completed { story_count, usage } => {
                                    this.finish_generation_ui(page_gen, feature_gen, cx);
                                    let count = this.stories.len().max(story_count);
                                    let ai_output = if count == 1 {
                                        "1 story".to_string()
                                    } else {
                                        format!("{count} stories")
                                    };
                                    let ctx_ref = this
                                        .selected_page_id
                                        .as_deref()
                                        .map(|id| format!("Confluence - {id}"));
                                    let model_id = this.selected_model.clone();
                                    let db_session_id = app_state.update(cx, |state, cx| {
                                        let sid = state.record_completed_tool_session(
                                            "Story Writer",
                                            ctx_ref.as_deref(),
                                            Some(&ai_output),
                                            "Story Generation",
                                            &model_id,
                                            &usage,
                                            cx,
                                        );
                                        cx.notify();
                                        sid
                                    });
                                    this.last_db_session_id = db_session_id;
                                    this.generation_usage = Some(usage);
                                    if story_count == 0 {
                                        if this.stories.is_empty() {
                                            this.stage = StoryWriterStage::Idle;
                                            this.context_expanded = false;
                                        }
                                        this.validation_error = Some(
                                            "Copilot completed without returning any structured user stories. Please check the page content and try again."
                                                .to_string(),
                                        );
                                    } else {
                                        NotificationService::show_if_unfocused(
                                            window,
                                            "Story Writer Complete",
                                            format!("Generated {ai_output}."),
                                        );
                                    }
                                    cx.notify();
                                }
                                StoryGenerationStreamEvent::TimedOut { timeout_secs } => {
                                    this.finish_generation_ui(page_gen, feature_gen, cx);
                                    if this.stories.is_empty() {
                                        this.stage = StoryWriterStage::Idle;
                                        this.context_expanded = false;
                                    }
                                    this.validation_error = Some(format!(
                                        "Story generation timed out after {timeout_secs} seconds without Copilot output."
                                    ));
                                    open_timeout_secs = Some(timeout_secs);
                                    cx.notify();
                                }
                                StoryGenerationStreamEvent::Cancelled => {
                                    this.finish_generation_ui(page_gen, feature_gen, cx);
                                    if this.stories.is_empty() {
                                        this.stage = StoryWriterStage::Idle;
                                        this.context_expanded = false;
                                    }
                                    this.status_notice =
                                        Some("Story generation cancelled.".to_string());
                                    cx.notify();
                                }
                                StoryGenerationStreamEvent::Error(msg) => {
                                    this.finish_generation_ui(page_gen, feature_gen, cx);
                                    if this.stories.is_empty() {
                                        this.stage = StoryWriterStage::Idle;
                                        this.context_expanded = false;
                                    }
                                    this.validation_error = Some(msg);
                                    cx.notify();
                                }
                            }
                        });

                        if let Some(secs) = open_timeout_secs {
                            let view_for_retry = view.clone();
                            open_timeout_modal(
                                "Story Writer",
                                secs,
                                move |window, cx| {
                                    view_for_retry.update(cx, |this, cx| {
                                        this.handle_generate_stories(window, cx);
                                    });
                                },
                                window,
                                cx,
                            );
                        }
                    });
                }
            })
            .detach();
    }

    fn finish_generation_ui(&mut self, page_gen: u64, feature_gen: u64, cx: &mut Context<Self>) {
        self.active_handle = None;
        self.is_generating = false;
        if self.page_fetch_gen == page_gen {
            self.fetching_page = false;
        }
        if self.feature_fetch_gen == feature_gen {
            self.fetching_feature = false;
        }
        self.page_search
            .update(cx, |input, cx| input.set_disabled(false, cx));
        self.feature_search
            .update(cx, |input, cx| input.set_disabled(false, cx));
        self.app_state.update(cx, |state, cx| {
            state.set_task_status(ActiveView::StoryWriter, None);
            cx.notify();
        });
    }

    pub(super) fn cancel_generation(&mut self, cx: &mut Context<Self>) {
        if !self.is_generating {
            return;
        }
        if let Some(handle) = self.active_handle.as_ref() {
            handle.cancel();
            self.app_state.update(cx, |state, cx| {
                state.set_task_status(
                    ActiveView::StoryWriter,
                    Some("Cancelling generation...".to_string()),
                );
                cx.notify();
            });
            cx.notify();
        } else {
            self.generation_id = self.generation_id.wrapping_add(1);
            let page_gen = self.page_fetch_gen;
            let feature_gen = self.feature_fetch_gen;
            self.finish_generation_ui(page_gen, feature_gen, cx);
            if self.stories.is_empty() {
                self.stage = StoryWriterStage::Idle;
                self.context_expanded = false;
            }
            self.status_notice = Some("Story generation cancelled.".to_string());
            cx.notify();
        }
    }

    pub(super) fn toggle_collapse(&mut self, card_id: usize, cx: &mut Context<Self>) {
        if let Some(item) = self.stories.iter_mut().find(|s| s.id == card_id) {
            item.collapsed = !item.collapsed;
            cx.notify();
        }
    }

    pub(super) fn start_edit(
        &mut self,
        card_id: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.stories.iter_mut().find(|s| s.id == card_id) else {
            return;
        };
        let story = item.story.clone();
        let title_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Story title")
                .default_value(story.title)
        });
        let description_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("As a... I want to... So that...")
                .default_value(story.description)
        });
        let ac_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("* Acceptance criterion 1\n* Acceptance criterion 2")
                .default_value(story.acceptance_criteria)
        });
        let notes_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Optional implementation notes or assumptions...")
                .default_value(story.notes.unwrap_or_default())
        });

        item.collapsed = false;
        item.editing = Some(StoryCardEditor {
            title_input,
            description_input,
            ac_input,
            notes_input,
        });
        cx.notify();
    }

    pub(super) fn cancel_edit(&mut self, card_id: usize, cx: &mut Context<Self>) {
        if let Some(item) = self.stories.iter_mut().find(|s| s.id == card_id) {
            item.editing = None;
            cx.notify();
        }
    }

    pub(super) fn save_edit(&mut self, card_id: usize, cx: &mut Context<Self>) {
        let Some(item) = self.stories.iter_mut().find(|s| s.id == card_id) else {
            return;
        };
        let Some(editor) = item.editing.take() else {
            return;
        };

        let title_raw = editor.title_input.read(cx).value().trim().to_string();
        if !title_raw.is_empty() {
            item.story.title = title_raw;
        }
        item.story.description = editor.description_input.read(cx).value().trim().to_string();
        item.story.acceptance_criteria = editor.ac_input.read(cx).value().trim().to_string();
        let notes_trimmed = editor.notes_input.read(cx).value().trim().to_string();
        item.story.notes = if notes_trimmed.is_empty() {
            None
        } else {
            Some(notes_trimmed)
        };
        item.edited = true;
        cx.notify();
    }

    pub(super) fn discard_story(&mut self, card_id: usize, cx: &mut Context<Self>) {
        if let Some(item) = self.stories.iter_mut().find(|s| s.id == card_id) {
            item.status = StoryCardStatus::Discarded;
            item.collapsed = true;
            item.editing = None;
            cx.notify();
        }
    }

    pub(super) fn create_story(
        &mut self,
        card_id: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(parent_feature_id) = self
            .selected_feature_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
        else {
            self.card_errors.insert(
                card_id,
                "Please select or enter a parent Feature ID before creating this story."
                    .to_string(),
            );
            cx.notify();
            return;
        };

        let Some(item) = self.stories.iter_mut().find(|s| s.id == card_id) else {
            return;
        };
        if matches!(
            item.status,
            StoryCardStatus::Creating | StoryCardStatus::Created
        ) {
            return;
        }

        let ticket_data = TicketData {
            id: None,
            title: item.story.title.clone(),
            description: item.story.description.clone(),
            acceptance_criteria: Some(item.story.acceptance_criteria.clone())
                .filter(|s| !s.trim().is_empty()),
        };
        let edited = item.edited;
        item.status = StoryCardStatus::Creating;
        self.card_errors.remove(&card_id);
        cx.notify();

        let settings = self.app_state.read(cx).settings.clone();
        let story_type = if settings.story_type.trim().is_empty() {
            "Product Backlog Item".to_string()
        } else {
            settings.story_type.trim().to_string()
        };

        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let res = spawn_tokio(async move {
                    let provider = build_issue_tracker_provider(&settings)?;
                    provider
                        .create_ticket(&story_type, &parent_feature_id, &ticket_data, edited)
                        .await
                })
                .await;

                let _ = cx.update(|_, cx| {
                    view.update(cx, |this, cx| {
                        let Some(item) = this.stories.iter_mut().find(|s| s.id == card_id) else {
                            return;
                        };
                        match res {
                            Ok(Ok(created_id)) => {
                                item.status = StoryCardStatus::Created;
                                item.collapsed = true;
                                item.editing = None;
                                this.card_errors.remove(&card_id);
                                if let Some(id) = created_id {
                                    this.created_ticket_ids.insert(card_id, id);
                                }
                                if let Some(sid) = this.last_db_session_id {
                                    this.app_state.update(cx, |state, cx| {
                                        state.increment_story_push_for_session(sid, cx);
                                        cx.notify();
                                    });
                                }
                            }
                            Ok(Err(err)) | Err(err) => {
                                item.status = StoryCardStatus::Draft;
                                this.card_errors.insert(card_id, err.to_string());
                            }
                        }
                        cx.notify();
                    });
                });
            })
            .detach();
    }
}
