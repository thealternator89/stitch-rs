use gpui_kit::{Context, Entity, Window};

use crate::app_state::{ActiveView, AppState};
use crate::features::pr_reviewer::service::{
    CheckoutError, CheckoutResult, PrCriticStreamEvent, PrReviewStreamEvent, VerifiedRepoPath,
};
use crate::infrastructure::notifications::NotificationService;
use crate::types::{PhaseRunStatus, ReviewCommentStatus};

use super::PrReviewerView;
use super::state::{
    CHECKOUT_PHASE_ID, CRITIC_PHASE_ID, CommentViewMode, ReviewPipelineEvent, ReviewerStage,
    SessionCheckoutInfo, compute_phase_progress_fraction,
};

impl PrReviewerView {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_pipeline_event(
        &mut self,
        pipeline_event: ReviewPipelineEvent,
        run_critic: bool,
        pr_id_for_status: &str,
        pr_repo_name: &str,
        app_state: &Entity<AppState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        match pipeline_event {
            ReviewPipelineEvent::CheckoutStatus(status) => {
                if let Some(p) = self
                    .phase_progress
                    .iter_mut()
                    .find(|p| p.id == CHECKOUT_PHASE_ID)
                {
                    p.status_text = Some(status.clone());
                }
                app_state.update(cx, |state, cx| {
                    state.set_task_status(ActiveView::PrReviewer, Some(status));
                    cx.notify();
                });
                None
            }
            ReviewPipelineEvent::CheckoutCompleted { verified, checkout } => {
                self.handle_checkout_completed(
                    verified,
                    checkout,
                    pr_id_for_status,
                    pr_repo_name,
                    app_state,
                    window,
                    cx,
                );
                None
            }
            ReviewPipelineEvent::CheckoutFailed(err) => {
                self.handle_checkout_failed(err, app_state, cx)
            }
            ReviewPipelineEvent::Review(event) => {
                self.handle_review_stream_event(
                    event,
                    run_critic,
                    pr_id_for_status,
                    app_state,
                    window,
                    cx,
                );
                None
            }
            ReviewPipelineEvent::CriticStarted => {
                self.is_critiquing = true;
                if let Some(p) = self
                    .phase_progress
                    .iter_mut()
                    .find(|p| p.id == CRITIC_PHASE_ID)
                {
                    p.status = PhaseRunStatus::Running;
                    p.status_text = Some("Critiquing generated comments...".to_string());
                }
                app_state.update(cx, |state, cx| {
                    state.set_task_status(
                        ActiveView::PrReviewer,
                        Some(format!("Critiquing PR #{pr_id_for_status}...")),
                    );
                    cx.notify();
                });
                None
            }
            ReviewPipelineEvent::Critic(critic_ev) => {
                self.handle_critic_stream_event(
                    critic_ev,
                    pr_id_for_status,
                    app_state,
                    window,
                    cx,
                );
                None
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_checkout_completed(
        &mut self,
        verified: VerifiedRepoPath,
        checkout: CheckoutResult,
        pr_id_for_status: &str,
        pr_repo_name: &str,
        app_state: &Entity<AppState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let canonical_str = verified.path.to_string_lossy().to_string();
        if verified.was_modified {
            self.repo_path_input.update(cx, |input, cx| {
                input.set_value(canonical_str, window, cx);
            });
            self.repo_path_modified = true;
        }
        if !pr_repo_name.trim().is_empty() {
            app_state.update(cx, |state, cx| {
                state
                    .settings
                    .repo_paths
                    .insert(pr_repo_name.to_string(), verified.path.clone());
                let _ = state.save_settings();
                cx.notify();
            });
        }
        let short_sha: String = checkout.commit_sha.chars().take(8).collect();
        let file_count = checkout.diff_files.len();
        if let Some(ref mut session) = self.active_session {
            session.repo_path = verified.path;
            session.checkout = Some(SessionCheckoutInfo {
                commit_sha: checkout.commit_sha,
                effective_repo_path: checkout.effective_repo_path,
                diff_files: checkout.diff_files,
                using_worktree: checkout.using_worktree,
            });
        }
        self.is_preparing_checkout = false;
        if let Some(p) = self
            .phase_progress
            .iter_mut()
            .find(|p| p.id == CHECKOUT_PHASE_ID)
        {
            p.status = PhaseRunStatus::Completed;
            p.status_text = Some(format!(
                "{short_sha} • {file_count} changed file{}",
                if file_count == 1 { "" } else { "s" }
            ));
        }
        let frac = compute_phase_progress_fraction(&self.phase_progress);
        app_state.update(cx, |state, cx| {
            state.set_task_status(
                ActiveView::PrReviewer,
                Some(format!("Reviewing PR #{pr_id_for_status}...")),
            );
            state.set_task_progress(ActiveView::PrReviewer, Some(frac));
            cx.notify();
        });
    }

    fn handle_checkout_failed(
        &mut self,
        err: CheckoutError,
        app_state: &Entity<AppState>,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        self.is_preparing_checkout = false;
        self.is_reviewing = false;
        self.is_critiquing = false;
        self.review_cancel_tx = None;
        self.active_session = None;
        self.phase_progress.clear();
        self.stage = ReviewerStage::Setup;
        app_state.update(cx, |state, cx| {
            state.set_task_status(ActiveView::PrReviewer, None);
            state.set_task_progress(ActiveView::PrReviewer, None);
            cx.notify();
        });
        match err {
            CheckoutError::DirtyRepo(msg) => {
                self.checkout_error = Some(msg.clone());
                Some(msg)
            }
            CheckoutError::Other(msg) => {
                self.checkout_error = Some(msg);
                None
            }
            CheckoutError::Cancelled => {
                self.status_notice = Some("Review cancelled during repository checkout.".to_string());
                None
            }
        }
    }

    fn handle_review_stream_event(
        &mut self,
        event: PrReviewStreamEvent,
        run_critic: bool,
        pr_id_for_status: &str,
        app_state: &Entity<AppState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            PrReviewStreamEvent::PhaseSkipped {
                phase_id,
                phase_title,
                reason,
            } => {
                if let Some(p) = self.phase_progress.iter_mut().find(|p| p.id == phase_id) {
                    p.title = phase_title;
                    p.status = PhaseRunStatus::Skipped;
                    p.reason = Some(reason);
                }
                let frac = compute_phase_progress_fraction(&self.phase_progress);
                app_state.update(cx, |state, cx| {
                    state.set_task_progress(ActiveView::PrReviewer, Some(frac));
                    cx.notify();
                });
            }
            PrReviewStreamEvent::PhaseStarted {
                phase_id,
                phase_title,
            } => {
                if let Some(p) = self.phase_progress.iter_mut().find(|p| p.id == phase_id) {
                    p.title = phase_title;
                    p.status = PhaseRunStatus::Running;
                }
            }
            PrReviewStreamEvent::PhaseStatus {
                phase_id,
                phase_title,
                status,
            } => {
                if let Some(p) = self.phase_progress.iter_mut().find(|p| p.id == phase_id) {
                    p.title = phase_title;
                    p.status_text = Some(status);
                }
            }
            PrReviewStreamEvent::Comment(comment) => {
                self.comments.push(comment);
            }
            PrReviewStreamEvent::PhaseCompleted {
                phase_id,
                phase_title,
                comment_count,
            } => {
                if let Some(p) = self.phase_progress.iter_mut().find(|p| p.id == phase_id) {
                    p.title = phase_title;
                    p.status = PhaseRunStatus::Completed;
                    p.comment_count = comment_count;
                }
                let frac = compute_phase_progress_fraction(&self.phase_progress);
                app_state.update(cx, |state, cx| {
                    state.set_task_progress(ActiveView::PrReviewer, Some(frac));
                    cx.notify();
                });
            }
            PrReviewStreamEvent::Finished {
                comments,
                usage,
                cleaned_up,
            } => {
                self.last_usage = Some(usage.clone());
                if self.comments.is_empty() && !comments.is_empty() {
                    self.comments = comments;
                }
                if cleaned_up
                    && let Some(ref mut session) = self.active_session
                {
                    session.checkout_cleaned_up = true;
                }
                if !run_critic {
                    self.is_preparing_checkout = false;
                    self.is_reviewing = false;
                    self.has_reviewed = true;
                    self.review_cancel_tx = None;
                    let comment_count = self.comments.len();
                    let ai_output = format!("{comment_count} comment(s)");
                    let ctx_ref = format!("PR - {pr_id_for_status}");
                    let model_id = self.selected_model.clone();
                    let sid = app_state.update(cx, |state, cx| {
                        state.set_task_status(ActiveView::PrReviewer, None);
                        let sid = state.record_completed_tool_session(
                            "PR Reviewer",
                            Some(&ctx_ref),
                            Some(&ai_output),
                            "PR Review",
                            &model_id,
                            &usage,
                            cx,
                        );
                        cx.notify();
                        sid
                    });
                    self.last_db_session_id = sid;
                    NotificationService::show_if_unfocused(
                        window,
                        "PR Review Complete",
                        format!("PR #{pr_id_for_status} review finished with {ai_output}."),
                    );
                }
            }
            PrReviewStreamEvent::Cancelled { cleaned_up } => {
                self.is_preparing_checkout = false;
                self.is_reviewing = false;
                self.is_critiquing = false;
                self.review_cancel_tx = None;
                if run_critic
                    && let Some(p) = self
                        .phase_progress
                        .iter_mut()
                        .find(|p| p.id == CRITIC_PHASE_ID)
                {
                    p.status = PhaseRunStatus::Skipped;
                    p.reason = Some("Review cancelled".to_string());
                }
                if cleaned_up
                    && let Some(ref mut session) = self.active_session
                {
                    session.checkout_cleaned_up = true;
                }
                app_state.update(cx, |state, cx| {
                    state.set_task_status(ActiveView::PrReviewer, None);
                    cx.notify();
                });
            }
            PrReviewStreamEvent::Error {
                message,
                cleaned_up,
            } => {
                self.is_preparing_checkout = false;
                self.is_reviewing = false;
                self.is_critiquing = false;
                self.review_cancel_tx = None;
                self.review_error = Some(message);
                if run_critic
                    && let Some(p) = self
                        .phase_progress
                        .iter_mut()
                        .find(|p| p.id == CRITIC_PHASE_ID)
                {
                    p.status = PhaseRunStatus::Skipped;
                    p.reason = Some("Review phase failed".to_string());
                }
                if cleaned_up
                    && let Some(ref mut session) = self.active_session
                {
                    session.checkout_cleaned_up = true;
                }
                app_state.update(cx, |state, cx| {
                    state.set_task_status(ActiveView::PrReviewer, None);
                    cx.notify();
                });
            }
        }
    }

    fn handle_critic_stream_event(
        &mut self,
        critic_ev: PrCriticStreamEvent,
        pr_id_for_status: &str,
        app_state: &Entity<AppState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match critic_ev {
            PrCriticStreamEvent::Status(status) => {
                if let Some(p) = self
                    .phase_progress
                    .iter_mut()
                    .find(|p| p.id == CRITIC_PHASE_ID)
                {
                    p.status_text = Some(status);
                }
            }
            PrCriticStreamEvent::Finished {
                comments,
                usage,
                cleaned_up,
            } => {
                if let Some(ref mut prev) = self.last_usage {
                    prev.input_tokens = prev.input_tokens.saturating_add(usage.input_tokens);
                    prev.output_tokens = prev.output_tokens.saturating_add(usage.output_tokens);
                    prev.cache_read_tokens = prev
                        .cache_read_tokens
                        .saturating_add(usage.cache_read_tokens);
                    prev.cost += usage.cost;
                    if let Some(critic_phases) = usage.phases {
                        prev.phases.get_or_insert_with(Vec::new).extend(critic_phases);
                    }
                } else {
                    self.last_usage = Some(usage);
                }

                let active_count = comments
                    .iter()
                    .filter(|c| c.status != Some(ReviewCommentStatus::Rejected))
                    .count();
                self.critiqued_comments = comments;
                self.has_critiqued = true;
                self.comment_view_mode = CommentViewMode::Critiqued;
                self.is_critiquing = false;
                self.is_preparing_checkout = false;
                self.is_reviewing = false;
                self.has_reviewed = true;
                self.review_cancel_tx = None;

                if let Some(p) = self
                    .phase_progress
                    .iter_mut()
                    .find(|p| p.id == CRITIC_PHASE_ID)
                {
                    p.status = PhaseRunStatus::Completed;
                    p.comment_count = active_count;
                    p.status_text = Some("Critic phase complete.".to_string());
                }
                if cleaned_up
                    && let Some(ref mut session) = self.active_session
                {
                    session.checkout_cleaned_up = true;
                }
                let ai_output = format!("{active_count} comment(s)");
                let ctx_ref = format!("PR - {pr_id_for_status}");
                let model_id = self.selected_model.clone();
                let combined_usage = self.last_usage.clone().unwrap_or_default();
                let sid = app_state.update(cx, |state, cx| {
                    state.set_task_status(ActiveView::PrReviewer, None);
                    let sid = state.record_completed_tool_session(
                        "PR Reviewer",
                        Some(&ctx_ref),
                        Some(&ai_output),
                        "PR Review",
                        &model_id,
                        &combined_usage,
                        cx,
                    );
                    cx.notify();
                    sid
                });
                self.last_db_session_id = sid;
                NotificationService::show_if_unfocused(
                    window,
                    "PR Review & Critic Complete",
                    format!("PR #{pr_id_for_status} review finished with {ai_output}."),
                );
            }
            PrCriticStreamEvent::Cancelled { cleaned_up } => {
                self.is_critiquing = false;
                self.is_preparing_checkout = false;
                self.is_reviewing = false;
                self.review_cancel_tx = None;
                if let Some(p) = self
                    .phase_progress
                    .iter_mut()
                    .find(|p| p.id == CRITIC_PHASE_ID)
                {
                    p.status = PhaseRunStatus::Skipped;
                    p.reason = Some("Critic cancelled".to_string());
                }
                if cleaned_up
                    && let Some(ref mut session) = self.active_session
                {
                    session.checkout_cleaned_up = true;
                }
                app_state.update(cx, |state, cx| {
                    state.set_task_status(ActiveView::PrReviewer, None);
                    cx.notify();
                });
            }
            PrCriticStreamEvent::Error {
                message,
                cleaned_up,
            } => {
                self.is_critiquing = false;
                self.is_preparing_checkout = false;
                self.is_reviewing = false;
                self.has_reviewed = true;
                self.review_cancel_tx = None;
                self.comment_view_mode = CommentViewMode::Unvalidated;
                self.review_error = Some(format!("Critic phase failed: {message}"));
                if let Some(p) = self
                    .phase_progress
                    .iter_mut()
                    .find(|p| p.id == CRITIC_PHASE_ID)
                {
                    p.status = PhaseRunStatus::Skipped;
                    p.reason = Some(format!("Critic failed: {message}"));
                }
                if cleaned_up
                    && let Some(ref mut session) = self.active_session
                {
                    session.checkout_cleaned_up = true;
                }
                let raw_count = self.comments.len();
                let ai_output = format!("{raw_count} comment(s)");
                let ctx_ref = format!("PR - {pr_id_for_status}");
                let model_id = self.selected_model.clone();
                let combined_usage = self.last_usage.clone().unwrap_or_default();
                let sid = app_state.update(cx, |state, cx| {
                    state.set_task_status(ActiveView::PrReviewer, None);
                    let sid = state.record_completed_tool_session(
                        "PR Reviewer",
                        Some(&ctx_ref),
                        Some(&ai_output),
                        "PR Review",
                        &model_id,
                        &combined_usage,
                        cx,
                    );
                    cx.notify();
                    sid
                });
                self.last_db_session_id = sid;
            }
        }
    }
}
