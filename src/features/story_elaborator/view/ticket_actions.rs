use gpui_kit::{App, Context, Window};

use crate::app_state::ActiveView;
use crate::infrastructure::providers::build_issue_tracker_provider;
use crate::infrastructure::runtime::spawn_tokio;
use crate::ui::components::{
    AutocompleteEvent, AutocompleteOption, ChatSender, ResetState, browse_single_directory,
    copy_text_with_feedback, normalize_default_model, open_reset_confirm_modal,
};

use super::StoryElaboratorView;
use super::state::{ElaboratorStage, FeedItem};

impl StoryElaboratorView {
    pub(super) fn browse_repo_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.stage != ElaboratorStage::Idle {
            return;
        }
        let view = cx.entity();
        browse_single_directory(
            "Select Local Repository Directory",
            window,
            cx,
            move |selected, window, cx| {
                view.update(cx, |this, cx| {
                    let path_str = selected.to_string_lossy().to_string();
                    this.repo_path_input.update(cx, |input, cx| {
                        input.set_value(path_str, window, cx);
                    });
                    this.validation_error = None;
                    cx.notify();
                });
            },
        );
    }

    pub(super) fn handle_ticket_autocomplete_event(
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
                            provider.search_tickets(&query, None).await
                        })
                        .await;

                        let _ = cx.update(|_, cx| {
                            view.update(cx, |this, cx| {
                                let mapped = match res {
                                    Ok(Ok(tickets)) => {
                                        let mut opts = Vec::with_capacity(tickets.len());
                                        for ticket in tickets {
                                            if let Some(id) = ticket.id.clone() {
                                                this.ticket_search_cache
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
                                this.ticket_search.update(cx, |input, cx| {
                                    input.set_results(request_id, mapped, cx);
                                });
                            });
                        });
                    })
                    .detach();
            }
            AutocompleteEvent::Selected(opt) => {
                self.selected_ticket_id = Some(opt.id.clone());
                self.validation_error = None;
                self.status_notice = None;
                if let Some(cached) = self.ticket_search_cache.get(&opt.id).cloned() {
                    self.fetched_ticket = Some(cached);
                    cx.notify();
                } else {
                    self.fetch_ticket_by_id(&opt.id, window, cx);
                }
            }
            AutocompleteEvent::DirectValueChanged(maybe_id) => {
                self.selected_ticket_id = maybe_id;
                if self.selected_ticket_id.is_none() {
                    self.ticket_fetch_generation = self.ticket_fetch_generation.wrapping_add(1);
                    self.fetched_ticket = None;
                    self.fetching_ticket = false;
                }
                cx.notify();
            }
            AutocompleteEvent::Cleared => {
                self.ticket_fetch_generation = self.ticket_fetch_generation.wrapping_add(1);
                self.selected_ticket_id = None;
                self.fetched_ticket = None;
                self.fetching_ticket = false;
                self.ticket_search_cache.clear();
                cx.notify();
            }
        }
    }

    pub(super) fn fetch_ticket_by_id(
        &mut self,
        ticket_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let settings = self.app_state.read(cx).settings.clone();
        let ticket_id_owned = ticket_id.trim().to_string();
        if ticket_id_owned.is_empty() {
            return;
        }

        self.ticket_fetch_generation = self.ticket_fetch_generation.wrapping_add(1);
        let fetch_gen = self.ticket_fetch_generation;
        self.fetching_ticket = true;
        self.validation_error = None;
        cx.notify();

        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let res = spawn_tokio(async move {
                    let provider = build_issue_tracker_provider(&settings)?;
                    provider.fetch_ticket(&ticket_id_owned).await
                })
                .await;

                let _ = cx.update(|_, cx| {
                    view.update(cx, |this, cx| {
                        if this.ticket_fetch_generation != fetch_gen {
                            return;
                        }
                        this.fetching_ticket = false;
                        match res {
                            Ok(Ok(ticket)) => {
                                if let Some(id) = ticket.id.clone() {
                                    this.ticket_search_cache.insert(id, ticket.clone());
                                }
                                this.fetched_ticket = Some(ticket);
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

    pub(super) fn reset_state(&self, cx: &App) -> ResetState {
        if self.is_generating || self.is_posting {
            return ResetState::NeedsConfirmation { is_running: true };
        }
        if self.stage != ElaboratorStage::Idle
            || !self.plan_markdown.is_empty()
            || !self.feed.is_empty()
        {
            return ResetState::NeedsConfirmation { is_running: false };
        }
        let has_dirty_inputs = self.ticket_search.read(cx).has_value(cx)
            || self.selected_ticket_id.is_some()
            || self.fetched_ticket.is_some()
            || self.fetching_ticket
            || !self.repo_path_input.read(cx).value().trim().is_empty()
            || self.branch_input.read(cx).value().trim() != "develop"
            || !self
                .additional_context_input
                .read(cx)
                .value()
                .trim()
                .is_empty()
            || self.user_overrode_model
            || self.validation_error.is_some()
            || self.status_notice.is_some()
            || self.publish_feedback.is_some();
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
                    "This will cancel the active elaboration session, clean up any temporary worktree, and clear all Q&A history, plans, and form inputs."
                } else {
                    "This will end the current elaboration session and clear the Q&A history, implementation plan, and all form inputs."
                };
                open_reset_confirm_modal(
                    "Story Elaborator",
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
        self.publish_gen = self.publish_gen.wrapping_add(1);
        self.copy_feedback.reset();
        self.stop_and_reset(false, window, cx);

        self.ticket_search
            .update(cx, |input, cx| input.clear(window, cx));
        self.ticket_search_cache.clear();
        self.selected_ticket_id = None;
        self.fetched_ticket = None;
        self.fetching_ticket = false;
        self.repo_path_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.branch_input
            .update(cx, |input, cx| input.set_value("develop", window, cx));
        self.additional_context_input
            .update(cx, |input, cx| input.set_value("", window, cx));

        let default_model =
            normalize_default_model(&self.app_state.read(cx).settings.copilot_model);
        self.user_overrode_model = false;
        self.selected_model = default_model.clone();
        self.model_dropdown.update(cx, |dd, cx| {
            dd.set_selected_model(default_model, window, cx);
        });

        self.status_notice = None;
        cx.notify();
    }

    pub(super) fn push_status_item(&mut self, text: String, cx: &mut Context<Self>) {
        self.feed.push(FeedItem::Status { text });
        self.feed_scroll_handle.scroll_to_bottom();
        cx.notify();
    }

    pub(super) fn push_chat_item(
        &mut self,
        sender: ChatSender,
        text: String,
        cx: &mut Context<Self>,
    ) {
        let uid = self.next_feed_uid;
        self.next_feed_uid += 1;
        self.feed.push(FeedItem::Chat { uid, sender, text });
        self.feed_scroll_handle.scroll_to_bottom();
        cx.notify();
    }

    pub(super) fn push_refined_plan(&mut self, markdown: String, cx: &mut Context<Self>) {
        let uid = self.next_feed_uid;
        self.next_feed_uid += 1;
        self.feed.push(FeedItem::RefinedPlan {
            uid,
            markdown,
            expanded: false,
        });
        self.feed_scroll_handle.scroll_to_bottom();
        cx.notify();
    }

    pub(super) fn toggle_feed_plan(&mut self, target_uid: usize, cx: &mut Context<Self>) {
        if let Some(FeedItem::RefinedPlan { expanded, .. }) = self
            .feed
            .iter_mut()
            .find(|item| matches!(item, FeedItem::RefinedPlan { uid, .. } if *uid == target_uid))
        {
            *expanded = !*expanded;
            cx.notify();
        }
    }

    pub(super) fn copy_plan(&mut self, cx: &mut Context<Self>) {
        if self.plan_markdown.trim().is_empty() {
            return;
        }
        let text = self.plan_markdown.clone();
        let mut copy_feedback = self.copy_feedback;
        copy_text_with_feedback(text, &mut copy_feedback, cx, |this| &mut this.copy_feedback);
        self.copy_feedback = copy_feedback;
    }

    pub(super) fn post_plan_comment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_posting || self.is_refining || self.plan_markdown.trim().is_empty() {
            return;
        }
        let ticket_id = self
            .fetched_ticket
            .as_ref()
            .and_then(|t| t.id.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| self.active_ticket_id.clone())
            .or_else(|| {
                self.selected_ticket_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            });

        let Some(ticket_id) = ticket_id else {
            self.publish_feedback = Some(Err("No ticket ID available for commenting.".to_string()));
            cx.notify();
            return;
        };

        let settings = self.app_state.read(cx).settings.clone();
        let comment_text = self.plan_markdown.clone();

        self.is_posting = true;
        self.publish_feedback = None;
        self.publish_gen = self.publish_gen.wrapping_add(1);
        let pub_gen = self.publish_gen;
        self.app_state.update(cx, |state, cx| {
            state.set_task_status(
                ActiveView::StoryElaborator,
                Some("Posting plan comment to ticket...".to_string()),
            );
            cx.notify();
        });
        cx.notify();

        let view = cx.entity();
        let app_state = self.app_state.clone();
        window
            .spawn(cx, async move |cx| {
                let res = spawn_tokio(async move {
                    let provider = build_issue_tracker_provider(&settings)?;
                    provider
                        .add_comment(&ticket_id, &comment_text, false)
                        .await?;
                    Ok::<_, anyhow::Error>(format!(
                        "Implementation plan added as comment on ticket #{ticket_id}."
                    ))
                })
                .await;

                let outcome = match res {
                    Ok(Ok(msg)) => Ok(msg),
                    Ok(Err(err)) | Err(err) => Err(err.to_string()),
                };

                let _ = cx.update(|_, cx| {
                    view.update(cx, |this, cx| {
                        if this.publish_gen != pub_gen {
                            return;
                        }
                        this.is_posting = false;
                        let succeeded = outcome.is_ok();
                        let sid_opt = this.active_db_session_id;
                        this.publish_feedback = Some(outcome);
                        app_state.update(cx, |state, cx| {
                            state.set_task_status(ActiveView::StoryElaborator, None);
                            if succeeded && let Some(sid) = sid_opt {
                                state.record_push_for_session(sid, "1 comment", cx);
                            }
                            cx.notify();
                        });
                        cx.notify();
                    });
                });
            })
            .detach();
    }
}
