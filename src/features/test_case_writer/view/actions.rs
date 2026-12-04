use gpui_kit::{Context, Point, Window};

use crate::app_state::ActiveView;
use crate::features::test_case_writer::service::{
    self, TestCaseGenerationRequest, TestCaseGenerationStreamEvent,
};
use crate::infrastructure::notifications::NotificationService;
use crate::infrastructure::providers::build_issue_tracker_provider;
use crate::infrastructure::runtime::spawn_tokio;
use crate::types::TicketData;
use crate::ui::components::{AutocompleteEvent, AutocompleteOption, open_timeout_modal};

use super::TestCaseWriterView;
use super::state::{PublishAction, TestCaseWriterStage};

impl TestCaseWriterView {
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
                                    Ok(Err(err)) => Err(err.to_string()),
                                    Err(err) => Err(err.to_string()),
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
                            Ok(Err(err)) => {
                                this.validation_error = Some(err.to_string());
                            }
                            Err(err) => {
                                this.validation_error = Some(err.to_string());
                            }
                        }
                        cx.notify();
                    });
                });
            })
            .detach();
    }

    pub(super) fn handle_generate_test_cases(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_generating {
            return;
        }

        let Some(ticket_id) = self
            .selected_ticket_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
        else {
            self.validation_error =
                Some("Please search for a ticket or enter a Ticket ID.".to_string());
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
        self.publish_feedback = None;
        self.stage = TestCaseWriterStage::Workspace;
        self.context_expanded = false;
        self.rows.clear();
        self.selected_row_uid = None;
        self.table_scroll_handle.set_offset(Point::default());
        self.test_cases_modified = false;
        self.generation_usage = None;
        self.last_db_session_id = None;
        self.copy_feedback.reset();
        self.is_generating = true;
        self.fetching_ticket = true;
        self.generation_id = self.generation_id.wrapping_add(1);
        self.ticket_fetch_generation = self.ticket_fetch_generation.wrapping_add(1);
        let run_gen = self.generation_id;
        let fetch_gen = self.ticket_fetch_generation;

        self.ticket_search
            .update(cx, |input, cx| input.set_disabled(true, cx));

        self.app_state.update(cx, |state, cx| {
            state.set_task_status(
                ActiveView::TestCaseWriter,
                Some("Fetching ticket details...".to_string()),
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
                    let provider = build_issue_tracker_provider(&settings_for_fetch)?;
                    provider.fetch_ticket(&ticket_id).await
                })
                .await;

                let fetched_ticket = match res {
                    Ok(Ok(ticket)) => ticket,
                    Ok(Err(err)) => {
                        let msg = err.to_string();
                        let _ = cx.update(|_, cx| {
                            view.update(cx, |this, cx| {
                                if this.generation_id != run_gen {
                                    return;
                                }
                                this.finish_generation_ui(fetch_gen, cx);
                                if this.rows.is_empty() {
                                    this.stage = TestCaseWriterStage::Idle;
                                    this.context_expanded = false;
                                }
                                this.validation_error = Some(msg);
                                cx.notify();
                            });
                        });
                        return;
                    }
                    Err(err) => {
                        let msg = err.to_string();
                        let _ = cx.update(|_, cx| {
                            view.update(cx, |this, cx| {
                                if this.generation_id != run_gen {
                                    return;
                                }
                                this.finish_generation_ui(fetch_gen, cx);
                                if this.rows.is_empty() {
                                    this.stage = TestCaseWriterStage::Idle;
                                    this.context_expanded = false;
                                }
                                this.validation_error = Some(msg);
                                cx.notify();
                            });
                        });
                        return;
                    }
                };

                let mut rx_opt = None;
                let _ = cx.update(|_, cx| {
                    view.update(cx, |this, cx| {
                        if this.generation_id != run_gen {
                            return;
                        }
                        if this.ticket_fetch_generation == fetch_gen {
                            this.fetching_ticket = false;
                        }
                        if let Some(id) = fetched_ticket.id.clone() {
                            this.ticket_search_cache
                                .insert(id, fetched_ticket.clone());
                        }
                        this.fetched_ticket = Some(fetched_ticket.clone());

                        app_state.update(cx, |state, cx| {
                            state.set_task_status(
                                ActiveView::TestCaseWriter,
                                Some("Generating test cases with Copilot...".to_string()),
                            );
                            cx.notify();
                        });

                        let (handle, rx) = service::generate_test_cases(
                            copilot,
                            TestCaseGenerationRequest {
                                ticket_data: fetched_ticket,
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
                                TestCaseGenerationStreamEvent::TestCase(tc) => {
                                    this.push_test_case(tc, cx);
                                    let count = this.active_test_case_count();
                                    app_state.update(cx, |state, cx| {
                                        state.set_task_status(
                                            ActiveView::TestCaseWriter,
                                            Some(format!(
                                                "Generating test cases ({count} drafted)..."
                                            )),
                                        );
                                        cx.notify();
                                    });
                                }
                                TestCaseGenerationStreamEvent::Completed { count, usage } => {
                                    this.finish_generation_ui(fetch_gen, cx);
                                    let active_count = this.active_test_case_count().max(count);
                                    let ai_output = format!("{active_count} test case(s)");
                                    let ctx_ref = this
                                        .selected_ticket_id
                                        .as_deref()
                                        .map(|id| format!("Ticket - {id}"));
                                    let model_id = this.selected_model.clone();
                                    let db_session_id = app_state.update(cx, |state, cx| {
                                        let sid = state.record_completed_tool_session(
                                            "Test Case Writer",
                                            ctx_ref.as_deref(),
                                            Some(&ai_output),
                                            "Test Case Generation",
                                            &model_id,
                                            &usage,
                                            cx,
                                        );
                                        cx.notify();
                                        sid
                                    });
                                    this.last_db_session_id = db_session_id;
                                    this.generation_usage = Some(usage);
                                    if count == 0 {
                                        if this.rows.is_empty() {
                                            this.stage = TestCaseWriterStage::Idle;
                                            this.context_expanded = false;
                                        }
                                        this.validation_error = Some(
                                            "Copilot completed without returning any structured test cases. Please review the ticket content and try again."
                                                .to_string(),
                                        );
                                    } else {
                                        NotificationService::show_if_unfocused(
                                            window,
                                            "Test Case Writer Complete",
                                            format!("Generated {ai_output}."),
                                        );
                                    }
                                    cx.notify();
                                }
                                TestCaseGenerationStreamEvent::TimedOut { timeout_secs } => {
                                    this.finish_generation_ui(fetch_gen, cx);
                                    if this.rows.is_empty() {
                                        this.stage = TestCaseWriterStage::Idle;
                                        this.context_expanded = false;
                                    }
                                    this.validation_error = Some(format!(
                                        "Test case generation timed out after {timeout_secs} seconds without Copilot output."
                                    ));
                                    open_timeout_secs = Some(timeout_secs);
                                    cx.notify();
                                }
                                TestCaseGenerationStreamEvent::Cancelled => {
                                    this.finish_generation_ui(fetch_gen, cx);
                                    if this.rows.is_empty() {
                                        this.stage = TestCaseWriterStage::Idle;
                                        this.context_expanded = false;
                                    }
                                    this.status_notice =
                                        Some("Test case generation cancelled.".to_string());
                                    cx.notify();
                                }
                                TestCaseGenerationStreamEvent::Error(msg) => {
                                    this.finish_generation_ui(fetch_gen, cx);
                                    if this.rows.is_empty() {
                                        this.stage = TestCaseWriterStage::Idle;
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
                                "Test Case Writer",
                                secs,
                                move |window, cx| {
                                    view_for_retry.update(cx, |this, cx| {
                                        this.handle_generate_test_cases(window, cx);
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

    pub(super) fn finish_generation_ui(&mut self, fetch_gen: u64, cx: &mut Context<Self>) {
        self.active_handle = None;
        self.is_generating = false;
        if self.ticket_fetch_generation == fetch_gen {
            self.fetching_ticket = false;
        }
        self.ticket_search
            .update(cx, |input, cx| input.set_disabled(false, cx));
        self.app_state.update(cx, |state, cx| {
            state.set_task_status(ActiveView::TestCaseWriter, None);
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
                    ActiveView::TestCaseWriter,
                    Some("Cancelling generation...".to_string()),
                );
                cx.notify();
            });
            cx.notify();
        } else {
            self.generation_id = self.generation_id.wrapping_add(1);
            let fetch_gen = self.ticket_fetch_generation;
            self.finish_generation_ui(fetch_gen, cx);
            if self.rows.is_empty() {
                self.stage = TestCaseWriterStage::Idle;
                self.context_expanded = false;
            }
            self.status_notice = Some("Test case generation cancelled.".to_string());
            cx.notify();
        }
    }

    pub(super) fn publish_test_cases(
        &mut self,
        action: PublishAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_generating || self.posting_action.is_some() {
            return;
        }
        let md_table = self.markdown_table();
        if md_table.is_empty() {
            return;
        }

        let ticket_id = self
            .fetched_ticket
            .as_ref()
            .and_then(|t| t.id.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| {
                self.selected_ticket_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            });

        let Some(ticket_id) = ticket_id else {
            self.publish_feedback = Some(Err("No ticket ID selected for publishing.".to_string()));
            cx.notify();
            return;
        };

        let settings = self.app_state.read(cx).settings.clone();
        let payload = service::format_test_cases_payload(&md_table);
        let edited = self.test_cases_modified;

        self.posting_action = Some(action);
        self.publish_feedback = None;
        self.publish_gen = self.publish_gen.wrapping_add(1);
        let pub_gen = self.publish_gen;
        let status_label = match action {
            PublishAction::Comment => "Adding test cases comment to ticket...",
            PublishAction::Task => "Creating testing task on ticket...",
        };
        self.app_state.update(cx, |state, cx| {
            state.set_task_status(ActiveView::TestCaseWriter, Some(status_label.to_string()));
            cx.notify();
        });
        cx.notify();

        let view = cx.entity();
        let app_state = self.app_state.clone();
        window
            .spawn(cx, async move |cx| {
                let res = spawn_tokio(async move {
                    let provider = build_issue_tracker_provider(&settings)?;
                    match action {
                        PublishAction::Comment => {
                            provider.add_comment(&ticket_id, &payload, edited).await?;
                            Ok::<_, anyhow::Error>(format!(
                                "Added test cases comment to ticket #{ticket_id}."
                            ))
                        }
                        PublishAction::Task => {
                            let task_type = {
                                let t = settings.task_type.trim();
                                if t.is_empty() { "Task" } else { t }
                            };
                            let task_title = {
                                let t = settings.test_task_title.trim();
                                if t.is_empty() { "Testing" } else { t }
                            };
                            let created_id = provider
                                .create_ticket(
                                    task_type,
                                    &ticket_id,
                                    &TicketData {
                                        id: None,
                                        title: task_title.to_string(),
                                        description: payload,
                                        acceptance_criteria: None,
                                    },
                                    edited,
                                )
                                .await?;
                            Ok(match created_id {
                                Some(id) => {
                                    format!("Created testing task #{id} under #{ticket_id}.")
                                }
                                None => format!("Created testing task under #{ticket_id}."),
                            })
                        }
                    }
                })
                .await;

                let outcome = match res {
                    Ok(Ok(msg)) => Ok(msg),
                    Ok(Err(err)) => Err(err.to_string()),
                    Err(err) => Err(err.to_string()),
                };

                let _ = cx.update(|_, cx| {
                    view.update(cx, |this, cx| {
                        if this.publish_gen != pub_gen {
                            return;
                        }
                        this.posting_action = None;
                        let succeeded = outcome.is_ok();
                        this.publish_feedback = Some(outcome);
                        let sid_opt = this.last_db_session_id;
                        app_state.update(cx, |state, cx| {
                            state.set_task_status(ActiveView::TestCaseWriter, None);
                            if succeeded && let Some(sid) = sid_opt {
                                let pushed_label = match action {
                                    PublishAction::Comment => "1 comment",
                                    PublishAction::Task => "1 task",
                                };
                                state.record_push_for_session(sid, pushed_label, cx);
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
