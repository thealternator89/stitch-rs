use gpui_kit::{App, Context, Window};

use crate::app_state::ActiveView;
use crate::infrastructure::providers::{
    build_documentation_provider, build_issue_tracker_provider,
};
use crate::infrastructure::runtime::spawn_tokio;
use crate::ui::components::{
    AutocompleteEvent, AutocompleteOption, ResetState, normalize_default_model,
    open_reset_confirm_modal,
};

use super::StoryWriterView;
use super::state::{StoryCardStatus, StoryWriterStage};

impl StoryWriterView {
    pub(super) fn reset_state(&self, cx: &App) -> ResetState {
        let any_creating = self
            .stories
            .iter()
            .any(|s| s.status == StoryCardStatus::Creating);
        if self.is_generating || any_creating {
            return ResetState::NeedsConfirmation { is_running: true };
        }
        if self.stage == StoryWriterStage::Workspace || !self.stories.is_empty() {
            return ResetState::NeedsConfirmation { is_running: false };
        }
        let has_dirty_inputs = self.page_search.read(cx).has_value(cx)
            || self.feature_search.read(cx).has_value(cx)
            || self.selected_page_id.is_some()
            || self.fetched_page.is_some()
            || self.fetching_page
            || self.selected_feature_id.is_some()
            || self.fetched_feature.is_some()
            || self.fetching_feature
            || !self
                .additional_context_input
                .read(cx)
                .value()
                .trim()
                .is_empty()
            || self.user_overrode_model
            || self.validation_error.is_some()
            || self.status_notice.is_some();
        if has_dirty_inputs {
            ResetState::DirtyInputsOnly
        } else {
            ResetState::Clean
        }
    }

    pub(super) fn request_reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.reset_state(cx) {
            ResetState::Clean => {}
            ResetState::DirtyInputsOnly => self.reset(window, cx),
            ResetState::NeedsConfirmation { is_running } => {
                let view = cx.entity();
                let detail = if is_running {
                    "This will cancel the active operation and clear all drafted stories, edits, and selected Confluence/Feature inputs."
                } else {
                    "This will clear all generated stories, unsaved edits, and selected Confluence/Feature inputs."
                };
                open_reset_confirm_modal(
                    "Story Writer",
                    is_running,
                    detail,
                    move |window, cx| {
                        view.update(cx, |this, cx| {
                            this.reset(window, cx);
                        });
                    },
                    window,
                    cx,
                );
            }
        }
    }

    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.generation_id = self.generation_id.wrapping_add(1);
        self.page_fetch_gen = self.page_fetch_gen.wrapping_add(1);
        self.feature_fetch_gen = self.feature_fetch_gen.wrapping_add(1);
        if let Some(handle) = self.active_handle.take() {
            handle.cancel();
        }
        self.page_search
            .update(cx, |input, cx| input.clear(window, cx));
        self.feature_search
            .update(cx, |input, cx| input.clear(window, cx));
        self.page_search_cache.clear();
        self.selected_page_id = None;
        self.fetched_page = None;
        self.fetching_page = false;
        self.feature_search_cache.clear();
        self.selected_feature_id = None;
        self.fetched_feature = None;
        self.fetching_feature = false;
        self.additional_context_input
            .update(cx, |input, cx| input.set_value("", window, cx));

        let default_model =
            normalize_default_model(&self.app_state.read(cx).settings.copilot_model);
        self.user_overrode_model = false;
        self.selected_model = default_model.clone();
        self.model_dropdown.update(cx, |dd, cx| {
            dd.set_selected_model(default_model, window, cx);
        });

        self.stage = StoryWriterStage::Idle;
        self.context_expanded = false;
        self.stories.clear();
        self.is_generating = false;
        self.generation_usage = None;
        self.last_db_session_id = None;
        self.card_errors.clear();
        self.created_ticket_ids.clear();
        self.validation_error = None;
        self.status_notice = None;

        self.app_state.update(cx, |state, cx| {
            state.set_task_status(ActiveView::StoryWriter, None);
            cx.notify();
        });
        cx.notify();
    }

    pub(super) fn handle_page_autocomplete_event(
        &mut self,
        event: AutocompleteEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            AutocompleteEvent::SearchRequested { query, request_id } => {
                let settings = self.app_state.read(cx).settings.clone();
                let view = cx.entity();
                window
                    .spawn(cx, async move |cx| {
                        let res = spawn_tokio(async move {
                            let provider = build_documentation_provider(&settings)?;
                            provider.search_pages(&query).await
                        })
                        .await;

                        let _ = cx.update(|_, cx| {
                            view.update(cx, |this, cx| {
                                let mapped = match res {
                                    Ok(Ok(pages)) => {
                                        let mut opts = Vec::with_capacity(pages.len());
                                        for page in pages {
                                            this.page_search_cache
                                                .insert(page.id.clone(), page.clone());
                                            opts.push(AutocompleteOption {
                                                id: page.id,
                                                title: page.title,
                                                subtitle: None,
                                            });
                                        }
                                        Ok(opts)
                                    }
                                    Ok(Err(err)) | Err(err) => Err(err.to_string()),
                                };
                                this.page_search.update(cx, |input, cx| {
                                    input.set_results(request_id, mapped, cx);
                                });
                            });
                        });
                    })
                    .detach();
            }
            AutocompleteEvent::Selected(opt) => {
                self.selected_page_id = Some(opt.id.clone());
                self.validation_error = None;
                self.status_notice = None;
                if let Some(cached) = self.page_search_cache.get(&opt.id).cloned()
                    && !cached.body.is_empty()
                {
                    self.fetched_page = Some(cached);
                    cx.notify();
                    return;
                }
                self.fetch_page_by_id(&opt.id, window, cx);
            }
            AutocompleteEvent::DirectValueChanged(maybe_id) => {
                self.selected_page_id = maybe_id;
                if self.selected_page_id.is_none() {
                    self.page_fetch_gen = self.page_fetch_gen.wrapping_add(1);
                    self.fetched_page = None;
                    self.fetching_page = false;
                }
                cx.notify();
            }
            AutocompleteEvent::Cleared => {
                self.page_fetch_gen = self.page_fetch_gen.wrapping_add(1);
                self.selected_page_id = None;
                self.fetched_page = None;
                self.fetching_page = false;
                self.page_search_cache.clear();
                cx.notify();
            }
        }
    }

    pub(super) fn handle_feature_autocomplete_event(
        &mut self,
        event: AutocompleteEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            AutocompleteEvent::SearchRequested { query, request_id } => {
                let settings = self.app_state.read(cx).settings.clone();
                let view = cx.entity();
                window
                    .spawn(cx, async move |cx| {
                        let res = spawn_tokio(async move {
                            let provider = build_issue_tracker_provider(&settings)?;
                            let feature_type = settings.feature_type.trim();
                            let filter = if feature_type.is_empty() {
                                None
                            } else {
                                Some(feature_type)
                            };
                            provider.search_tickets(&query, filter).await
                        })
                        .await;

                        let _ = cx.update(|_, cx| {
                            view.update(cx, |this, cx| {
                                let mapped = match res {
                                    Ok(Ok(tickets)) => {
                                        let mut opts = Vec::with_capacity(tickets.len());
                                        for ticket in tickets {
                                            if let Some(id) = ticket.id.clone() {
                                                this.feature_search_cache
                                                    .insert(id.clone(), ticket.clone());
                                                opts.push(AutocompleteOption {
                                                    id,
                                                    title: ticket.title,
                                                    subtitle: None,
                                                });
                                            }
                                        }
                                        Ok(opts)
                                    }
                                    Ok(Err(err)) | Err(err) => Err(err.to_string()),
                                };
                                this.feature_search.update(cx, |input, cx| {
                                    input.set_results(request_id, mapped, cx);
                                });
                            });
                        });
                    })
                    .detach();
            }
            AutocompleteEvent::Selected(opt) => {
                self.selected_feature_id = Some(opt.id.clone());
                self.validation_error = None;
                self.status_notice = None;
                if let Some(cached) = self.feature_search_cache.get(&opt.id).cloned() {
                    self.fetched_feature = Some(cached);
                    cx.notify();
                } else {
                    self.fetch_feature_by_id(&opt.id, window, cx);
                }
            }
            AutocompleteEvent::DirectValueChanged(maybe_id) => {
                self.selected_feature_id = maybe_id;
                if self.selected_feature_id.is_none() {
                    self.feature_fetch_gen = self.feature_fetch_gen.wrapping_add(1);
                    self.fetched_feature = None;
                    self.fetching_feature = false;
                }
                cx.notify();
            }
            AutocompleteEvent::Cleared => {
                self.feature_fetch_gen = self.feature_fetch_gen.wrapping_add(1);
                self.selected_feature_id = None;
                self.fetched_feature = None;
                self.fetching_feature = false;
                self.feature_search_cache.clear();
                cx.notify();
            }
        }
    }

    pub(super) fn fetch_page_by_id(
        &mut self,
        page_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let settings = self.app_state.read(cx).settings.clone();
        let page_id_owned = page_id.trim().to_string();
        if page_id_owned.is_empty() {
            return;
        }

        self.page_fetch_gen = self.page_fetch_gen.wrapping_add(1);
        let generation = self.page_fetch_gen;
        self.fetching_page = true;
        self.validation_error = None;
        cx.notify();

        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let res = spawn_tokio(async move {
                    let provider = build_documentation_provider(&settings)?;
                    provider.fetch_page(&page_id_owned).await
                })
                .await;

                let _ = cx.update(|_, cx| {
                    view.update(cx, |this, cx| {
                        if this.page_fetch_gen != generation {
                            return;
                        }
                        this.fetching_page = false;
                        match res {
                            Ok(Ok(page)) => {
                                this.page_search_cache.insert(page.id.clone(), page.clone());
                                this.fetched_page = Some(page);
                            }
                            Ok(Err(err)) | Err(err) => {
                                this.validation_error = Some(err.to_string());
                            }
                        }
                        cx.notify();
                    });
                });
            })
            .detach();
    }

    pub(super) fn fetch_feature_by_id(
        &mut self,
        feature_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let settings = self.app_state.read(cx).settings.clone();
        let feature_id_owned = feature_id.trim().to_string();
        if feature_id_owned.is_empty() {
            return;
        }

        self.feature_fetch_gen = self.feature_fetch_gen.wrapping_add(1);
        let generation = self.feature_fetch_gen;
        self.fetching_feature = true;
        self.validation_error = None;
        cx.notify();

        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let res = spawn_tokio(async move {
                    let provider = build_issue_tracker_provider(&settings)?;
                    provider.fetch_ticket(&feature_id_owned).await
                })
                .await;

                let _ = cx.update(|_, cx| {
                    view.update(cx, |this, cx| {
                        if this.feature_fetch_gen != generation {
                            return;
                        }
                        this.fetching_feature = false;
                        match res {
                            Ok(Ok(ticket)) => {
                                if let Some(id) = ticket.id.clone() {
                                    this.feature_search_cache.insert(id, ticket.clone());
                                }
                                this.fetched_feature = Some(ticket);
                            }
                            Ok(Err(err)) | Err(err) => {
                                this.validation_error = Some(err.to_string());
                            }
                        }
                        cx.notify();
                    });
                });
            })
            .detach();
    }
}
