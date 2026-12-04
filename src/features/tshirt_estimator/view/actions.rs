use std::path::PathBuf;

use gpui_kit::{Context, Window};

use crate::app_state::ActiveView;
use crate::features::tshirt_estimator::service::{
    self, EstimationRequest, EstimationResult, EstimationStreamEvent,
};
use crate::infrastructure::notifications::NotificationService;
use crate::ui::components::{browse_single_directory, copy_text_with_feedback, open_timeout_modal};

use super::TShirtEstimatorView;
use super::state::EstimatorStage;

impl TShirtEstimatorView {
    pub(super) fn browse_repo_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
                    this.status_notice = None;
                    cx.notify();
                });
            },
        );
    }

    pub(super) fn start_estimation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.stage, EstimatorStage::Estimating) {
            return;
        }

        let description = self.description_input.read(cx).value().to_string();
        if description.trim().is_empty() {
            self.validation_error = Some("Please enter a proposed change description.".to_string());
            cx.notify();
            return;
        }

        let repo_raw = self.repo_path_input.read(cx).value().to_string();
        let repo_trimmed = repo_raw.trim();
        if repo_trimmed.is_empty() {
            self.validation_error = Some("Please select a local repository directory.".to_string());
            cx.notify();
            return;
        }

        let repo_path = PathBuf::from(repo_trimmed);
        if !repo_path.is_dir() {
            self.validation_error = Some(format!(
                "Repository path does not exist or is not a directory: {}",
                repo_path.display()
            ));
            cx.notify();
            return;
        }

        let branch = {
            let raw = self.branch_input.read(cx).value().to_string();
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                "develop".to_string()
            } else {
                trimmed.to_string()
            }
        };

        let (copilot, git, settings) = {
            let state = self.app_state.read(cx);
            (
                state.copilot_service.clone(),
                state.git_service.clone(),
                state.settings.clone(),
            )
        };

        self.validation_error = None;
        self.status_notice = None;
        self.status_logs.clear();
        self.logs_expanded = false;
        self.context_expanded = false;
        self.is_cancelling = false;
        self.copy_feedback.reset();
        self.stage = EstimatorStage::Estimating;
        self.estimation_gen = self.estimation_gen.wrapping_add(1);
        let run_gen = self.estimation_gen;

        self.app_state.update(cx, |state, cx| {
            state.set_task_status(
                ActiveView::TShirtEstimator,
                Some("Starting estimation...".to_string()),
            );
            cx.notify();
        });

        let req = EstimationRequest {
            description,
            repo_path,
            branch,
            model_override: self.selected_model.clone(),
            settings,
        };

        let (handle, mut rx) = service::start_estimation(copilot, git, req);
        self.active_handle = Some(handle);
        cx.notify();

        let view = cx.entity();
        let app_state = self.app_state.clone();

        window
            .spawn(cx, async move |cx| {
                while let Some(event) = rx.recv().await {
                    let _ = cx.update(|window, cx| {
                        let mut open_timeout_secs: Option<u64> = None;

                        view.update(cx, |this, cx| {
                            if this.estimation_gen != run_gen {
                                return;
                            }
                            match event {
                                EstimationStreamEvent::Status(line) => {
                                    this.status_logs.push(line.clone());
                                    this.terminal_scroll_handle.scroll_to_bottom();
                                    app_state.update(cx, |state, cx| {
                                        state.set_task_status(
                                            ActiveView::TShirtEstimator,
                                            Some(line),
                                        );
                                        cx.notify();
                                    });
                                    cx.notify();
                                }
                                EstimationStreamEvent::Completed(result) => {
                                    let size_label = result.size.label();
                                    let usage = result.usage.clone();
                                    let model_id = this.selected_model.clone();
                                    this.active_handle = None;
                                    this.is_cancelling = false;
                                    this.stage = EstimatorStage::Completed(result);
                                    app_state.update(cx, |state, cx| {
                                        state.set_task_status(ActiveView::TShirtEstimator, None);
                                        state.record_completed_tool_session(
                                            "T-Shirt Size Estimator",
                                            None,
                                            Some("T-Shirt Estimate"),
                                            "T-Shirt Estimation Session",
                                            &model_id,
                                            &usage,
                                            cx,
                                        );
                                        cx.notify();
                                    });
                                    NotificationService::show_if_unfocused(
                                        window,
                                        "T-Shirt Estimation Complete",
                                        format!("Estimated effort size: {size_label}"),
                                    );
                                    cx.notify();
                                }
                                EstimationStreamEvent::TimedOut { timeout_secs } => {
                                    this.active_handle = None;
                                    this.is_cancelling = false;
                                    this.stage = EstimatorStage::Error(format!(
                                        "Estimation timed out after {timeout_secs} seconds without Copilot output."
                                    ));
                                    app_state.update(cx, |state, cx| {
                                        state.set_task_status(ActiveView::TShirtEstimator, None);
                                        cx.notify();
                                    });
                                    open_timeout_secs = Some(timeout_secs);
                                    cx.notify();
                                }
                                EstimationStreamEvent::Cancelled => {
                                    this.active_handle = None;
                                    this.is_cancelling = false;
                                    this.context_expanded = false;
                                    this.stage = EstimatorStage::Idle;
                                    this.status_notice = Some("Estimation cancelled.".to_string());
                                    app_state.update(cx, |state, cx| {
                                        state.set_task_status(ActiveView::TShirtEstimator, None);
                                        cx.notify();
                                    });
                                    cx.notify();
                                }
                                EstimationStreamEvent::Error(msg) => {
                                    this.active_handle = None;
                                    this.is_cancelling = false;
                                    this.stage = EstimatorStage::Error(msg);
                                    app_state.update(cx, |state, cx| {
                                        state.set_task_status(ActiveView::TShirtEstimator, None);
                                        cx.notify();
                                    });
                                    cx.notify();
                                }
                            }
                        });

                        if let Some(secs) = open_timeout_secs {
                            let view_for_retry = view.clone();
                            open_timeout_modal(
                                "T-Shirt Size Estimator",
                                secs,
                                move |window, cx| {
                                    view_for_retry.update(cx, |this, cx| {
                                        this.start_estimation(window, cx);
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

    pub(super) fn cancel_estimation(&mut self, cx: &mut Context<Self>) {
        if self.is_cancelling {
            return;
        }
        if let Some(handle) = self.active_handle.as_ref() {
            self.is_cancelling = true;
            handle.cancel();
            self.status_logs
                .push("Cancelling estimation...".to_string());
            self.terminal_scroll_handle.scroll_to_bottom();
            cx.notify();
        }
    }

    pub(super) fn copy_result(&mut self, result: &EstimationResult, cx: &mut Context<Self>) {
        let text = format!(
            "Estimated Size: {}\n\nReasoning:\n{}",
            result.size.label(),
            result.reasoning
        );
        let mut copy_feedback = self.copy_feedback;
        copy_text_with_feedback(text, &mut copy_feedback, cx, |this| &mut this.copy_feedback);
        self.copy_feedback = copy_feedback;
    }
}
