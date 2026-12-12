use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::{App, Context, Window};
use tokio::sync::{mpsc, watch};

use crate::app_state::ActiveView;
use crate::features::pr_reviewer::service::{
    CheckoutError, PrCriticRequest, PrCriticStreamEvent, PrReviewRequest, PrReviewStreamEvent,
    verify_repo_path,
};
use crate::infrastructure::providers::build_code_review_provider;
use crate::infrastructure::runtime::runtime;
use crate::types::{
    AppSettings, CopilotModelInfo, PhaseProgress, PhaseRunStatus, PrMetadata, ReviewComment,
    ReviewPhase, resolve_effective_parallelism,
};
use crate::ui::components::{ResetState, normalize_default_model, open_reset_confirm_modal};

use super::PrReviewerView;
use super::comment_actions::open_dirty_repo_dialog;
use super::state::{
    ActiveReviewSession, CHECKOUT_PHASE_ID, CRITIC_PHASE_ID, CommentViewMode, PrSelectorTab,
    ReviewPipelineEvent, ReviewerStage, is_code_source_configured, is_phase_model_missing,
};

struct ValidatedReviewStart {
    pr: PrMetadata,
    pr_number: u64,
    repo_path: PathBuf,
    enabled_phases: Vec<ReviewPhase>,
    settings: AppSettings,
    available_models: Vec<CopilotModelInfo>,
    custom_instructions: String,
    run_critic: bool,
    target_branch: String,
    expected_repo: Option<String>,
}

struct PipelineWorkerArgs {
    pr_service: Arc<crate::features::pr_reviewer::service::PrReviewerService>,
    git: Arc<crate::infrastructure::git::GitService>,
    repo_path: PathBuf,
    pr: PrMetadata,
    pr_number: u64,
    pr_identifier: String,
    target_branch: String,
    expected_repo: Option<String>,
    enabled_phase_ids: Vec<String>,
    model_override: String,
    custom_instructions: String,
    max_parallelism: usize,
    persona_name: String,
    settings: AppSettings,
    available_models: Vec<CopilotModelInfo>,
    run_critic: bool,
    cancel_rx: watch::Receiver<bool>,
    pipeline_tx: mpsc::UnboundedSender<ReviewPipelineEvent>,
}

fn spawn_review_pipeline_worker(args: PipelineWorkerArgs) {
    runtime().spawn(async move {
        if *args.cancel_rx.borrow() {
            let _ = args.pipeline_tx.send(ReviewPipelineEvent::CheckoutFailed(
                CheckoutError::Cancelled,
            ));
            return;
        }

        let verified = verify_repo_path(&args.git, &args.repo_path).await;
        let code_provider = build_code_review_provider(&args.settings).ok();
        let status_tx = args.pipeline_tx.clone();
        let checkout = match args
            .pr_service
            .checkout_pr_with_progress(
                &verified.path,
                args.pr_number,
                &args.target_branch,
                args.expected_repo.as_deref(),
                code_provider.as_deref(),
                &args.settings,
                Some(args.cancel_rx.clone()),
                move |status| {
                    let _ = status_tx.send(ReviewPipelineEvent::CheckoutStatus(status));
                },
            )
            .await
        {
            Ok(co) => co,
            Err(err) => {
                let _ = args
                    .pipeline_tx
                    .send(ReviewPipelineEvent::CheckoutFailed(err));
                return;
            }
        };

        let _ = args
            .pipeline_tx
            .send(ReviewPipelineEvent::CheckoutCompleted {
                verified: verified.clone(),
                checkout: checkout.clone(),
            });

        let req = PrReviewRequest {
            repo_path: verified.path,
            pr: args.pr,
            enabled_phase_ids: args.enabled_phase_ids,
            model_override: args.model_override,
            custom_instructions: args.custom_instructions,
            max_parallelism: Some(args.max_parallelism),
            persona_name: args.persona_name,
            settings: args.settings,
            available_models: args.available_models,
            skip_cleanup: args.run_critic,
            prefetched_diff_files: Some(checkout.diff_files),
        };

        let repo_for_critic = req.repo_path.clone();
        let pr_for_critic = req.pr.clone();
        let model_for_critic = req.model_override.clone();
        let persona_for_critic = req.persona_name.clone();
        let settings_for_critic = req.settings.clone();
        let models_for_critic = req.available_models.clone();

        let (rev_tx, mut rev_rx) = mpsc::unbounded_channel::<PrReviewStreamEvent>();
        let pipeline_tx_rev = args.pipeline_tx.clone();
        let forward_rev = async move {
            let mut finished_comments: Option<Vec<ReviewComment>> = None;
            while let Some(ev) = rev_rx.recv().await {
                if let PrReviewStreamEvent::Finished { ref comments, .. } = ev {
                    finished_comments = Some(comments.clone());
                }
                let _ = pipeline_tx_rev.send(ReviewPipelineEvent::Review(ev));
            }
            finished_comments
        };

        let (_, finished_comments) = tokio::join!(
            args.pr_service
                .review_pr(req, args.cancel_rx.clone(), rev_tx),
            forward_rev
        );

        if args.run_critic
            && let Some(raw_comments) = finished_comments
        {
            let _ = args.pipeline_tx.send(ReviewPipelineEvent::CriticStarted);
            let (crit_tx, mut crit_rx) = mpsc::unbounded_channel::<PrCriticStreamEvent>();
            let pipeline_tx_crit = args.pipeline_tx.clone();
            let forward_crit = async move {
                while let Some(ev) = crit_rx.recv().await {
                    let _ = pipeline_tx_crit.send(ReviewPipelineEvent::Critic(ev));
                }
            };
            let critic_req = PrCriticRequest {
                repo_path: repo_for_critic,
                pr: pr_for_critic,
                pr_url_or_id: args.pr_identifier,
                comments: raw_comments,
                model_override: model_for_critic,
                persona_name: persona_for_critic,
                settings: settings_for_critic,
                available_models: models_for_critic,
            };
            tokio::join!(
                args.pr_service
                    .critique_comments(critic_req, args.cancel_rx, crit_tx),
                forward_crit
            );
        }
    });
}

impl PrReviewerView {
    pub(super) fn general_status_text(&self) -> String {
        if self.is_preparing_checkout {
            if let Some(p) = self
                .phase_progress
                .iter()
                .find(|p| p.id == CHECKOUT_PHASE_ID)
                && let Some(ref st) = p.status_text
            {
                return st.clone();
            }
            return "Preparing repository...".to_string();
        }
        let running: Vec<&PhaseProgress> = self
            .phase_progress
            .iter()
            .filter(|p| p.status == PhaseRunStatus::Running)
            .collect();
        if running.len() == 1 {
            let p = running[0];
            if let Some(ref st) = p.status_text {
                return format!("{}: {st}", p.title);
            }
            return format!("Running {}...", p.title);
        }
        if running.len() > 1 {
            return format!("Running {} review phases in parallel...", running.len());
        }
        if self.is_reviewing {
            return "Preparing review phases...".to_string();
        }
        "Idle".to_string()
    }

    pub(super) fn pr_identifier_for_post(&self, session: &ActiveReviewSession, cx: &App) -> String {
        session
            .pr
            .url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| {
                if self.active_tab == PrSelectorTab::Manual {
                    let manual = self.manual_pr_input.read(cx).value().trim().to_string();
                    if !manual.is_empty() {
                        return manual;
                    }
                }
                session.pr.id.clone()
            })
    }

    fn validate_review_start_inputs(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<ValidatedReviewStart> {
        let Some(pr) = self
            .selected_pr
            .clone()
            .or_else(|| self.active_session.as_ref().map(|s| s.pr.clone()))
        else {
            self.checkout_error = Some("Please select a Pull Request first.".to_string());
            cx.notify();
            return None;
        };

        let repo_raw = self.repo_path_input.read(cx).value().trim().to_string();
        if repo_raw.is_empty() {
            self.checkout_error = Some("Please select a local repository path.".to_string());
            cx.notify();
            return None;
        }
        let repo_path = PathBuf::from(&repo_raw);
        if !repo_path.is_dir() {
            self.checkout_error = Some(format!(
                "Selected repository directory does not exist: {}",
                repo_path.display()
            ));
            cx.notify();
            return None;
        }

        let Ok(pr_number) = pr.id.trim().parse::<u64>() else {
            self.checkout_error = Some(format!("Invalid PR ID: '{}'", pr.id));
            cx.notify();
            return None;
        };

        let enabled_phases: Vec<ReviewPhase> = self
            .phases
            .iter()
            .filter(|p| p.enabled)
            .map(|p| p.phase.clone())
            .collect();
        if enabled_phases.is_empty() {
            self.checkout_error =
                Some("Select at least one review phase to start the review.".to_string());
            cx.notify();
            return None;
        }
        if let Some(bad) = enabled_phases.iter().find(|p| p.template_error.is_some()) {
            self.checkout_error = bad.template_error.clone();
            cx.notify();
            return None;
        }

        let (settings, available_models) = {
            let state = self.app_state.read(cx);
            (state.settings.clone(), state.copilot_models.clone())
        };
        let custom_instructions = self.custom_instructions_input.read(cx).value().to_string();
        let run_critic = self.critic_enabled;
        let target_branch = if pr.target_branch.trim().is_empty() {
            "main".to_string()
        } else {
            pr.target_branch.trim().to_string()
        };
        let expected_repo =
            (!pr.repository_name.trim().is_empty()).then(|| pr.repository_name.clone());

        Some(ValidatedReviewStart {
            pr,
            pr_number,
            repo_path,
            enabled_phases,
            settings,
            available_models,
            custom_instructions,
            run_critic,
            target_branch,
            expected_repo,
        })
    }

    fn init_review_session_state(
        &mut self,
        validated: &ValidatedReviewStart,
        cx: &mut Context<Self>,
    ) -> String {
        let new_session = ActiveReviewSession {
            pr: validated.pr.clone(),
            repo_path: validated.repo_path.clone(),
            checkout: None,
            checkout_cleaned_up: false,
            model: self.selected_model.clone(),
            parallelism: self.max_parallelism,
            persona: self.selected_persona.clone(),
            custom_instructions: validated.custom_instructions.clone(),
        };
        let pr_identifier = self.pr_identifier_for_post(&new_session, cx);

        self.stage = ReviewerStage::Workspace;
        self.active_session = Some(new_session);
        self.context_expanded = false;
        self.show_diff_files = false;
        self.is_preparing_checkout = true;
        self.is_reviewing = true;
        self.is_critiquing = false;
        self.has_reviewed = false;
        self.has_critiqued = false;
        self.comments.clear();
        self.critiqued_comments.clear();
        self.comment_view_mode = if validated.run_critic {
            CommentViewMode::Critiqued
        } else {
            CommentViewMode::Unvalidated
        };
        self.collapsed_comments.clear();
        self.expanded_rejected_comments.clear();
        self.posting_comment_ids.clear();
        self.checkout_error = None;
        self.status_notice = None;
        self.review_error = None;
        self.post_error = None;
        self.last_usage = None;
        self.last_status_time = None;
        self.last_db_session_id = None;

        let mut initial_progress = vec![PhaseProgress {
            id: CHECKOUT_PHASE_ID.to_string(),
            title: "Prepare Repository".to_string(),
            group: String::new(),
            status: PhaseRunStatus::Running,
            status_text: Some("Verifying repository path...".to_string()),
            reason: None,
            comment_count: 0,
        }];
        initial_progress.extend(validated.enabled_phases.iter().map(|phase| PhaseProgress {
            id: phase.id.clone(),
            title: phase.title.clone(),
            group: phase.group.clone(),
            status: PhaseRunStatus::Pending,
            status_text: None,
            reason: None,
            comment_count: 0,
        }));
        if validated.run_critic {
            initial_progress.push(PhaseProgress {
                id: CRITIC_PHASE_ID.to_string(),
                title: "Critic".to_string(),
                group: String::new(),
                status: PhaseRunStatus::Pending,
                status_text: Some("Will run once the review phases have completed".to_string()),
                reason: None,
                comment_count: 0,
            });
        }
        self.phase_progress = initial_progress;

        pr_identifier
    }

    pub(super) fn handle_start_review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_reviewing || self.loading_pr_details {
            return;
        }
        let Some(validated) = self.validate_review_start_inputs(cx) else {
            return;
        };

        let pr_identifier = self.init_review_session_state(&validated, cx);
        let (cancel_tx, cancel_rx) = watch::channel(false);
        self.review_cancel_tx = Some(cancel_tx);
        self.review_gen = self.review_gen.wrapping_add(1);
        let run_gen = self.review_gen;
        let (pipeline_tx, mut pipeline_rx) = mpsc::unbounded_channel::<ReviewPipelineEvent>();

        let pr_id_for_status = validated.pr.id.clone();
        let pr_repo_name = validated.pr.repository_name.clone();
        let run_critic = validated.run_critic;
        self.app_state.update(cx, |state, cx| {
            state.set_task_status(
                ActiveView::PrReviewer,
                Some(format!(
                    "Preparing repository for PR #{pr_id_for_status}..."
                )),
            );
            state.set_task_progress(ActiveView::PrReviewer, Some(0.05));
            cx.notify();
        });
        cx.notify();

        let pr_service_for_stale = Arc::clone(&self.pr_service);
        spawn_review_pipeline_worker(PipelineWorkerArgs {
            pr_service: Arc::clone(&self.pr_service),
            git: Arc::clone(&self.git_service),
            repo_path: validated.repo_path,
            pr: validated.pr,
            pr_number: validated.pr_number,
            pr_identifier,
            target_branch: validated.target_branch,
            expected_repo: validated.expected_repo,
            enabled_phase_ids: validated.enabled_phases.into_iter().map(|p| p.id).collect(),
            model_override: self.selected_model.clone(),
            custom_instructions: validated.custom_instructions,
            max_parallelism: self.max_parallelism,
            persona_name: self.selected_persona.clone(),
            settings: validated.settings,
            available_models: validated.available_models,
            run_critic,
            cancel_rx,
            pipeline_tx,
        });

        let view = cx.entity();
        let app_state = self.app_state.clone();
        window
            .spawn(cx, async move |cx| {
                while let Some(pipeline_event) = pipeline_rx.recv().await {
                    let timestamp = chrono::Local::now().format("%H:%M:%S").to_string();
                    let mut dirty_message: Option<String> = None;
                    let _ = cx.update(|window, cx| {
                        view.update(cx, |this, cx| {
                            if this.review_gen != run_gen {
                                if let ReviewPipelineEvent::CheckoutCompleted { verified, .. } =
                                    pipeline_event
                                {
                                    let stale_service = Arc::clone(&pr_service_for_stale);
                                    runtime().spawn(async move {
                                        let _ =
                                            stale_service.cleanup_checkout(&verified.path).await;
                                    });
                                }
                                return;
                            }
                            this.last_status_time = Some(timestamp);
                            dirty_message = this.apply_pipeline_event(
                                pipeline_event,
                                run_critic,
                                &pr_id_for_status,
                                &pr_repo_name,
                                &app_state,
                                window,
                                cx,
                            );
                            cx.notify();
                        });

                        if let Some(msg) = dirty_message {
                            open_dirty_repo_dialog(msg, window, cx);
                        }
                    });
                }

                let _ = cx.update(|_, cx| {
                    view.update(cx, |this, cx| {
                        if this.review_gen != run_gen {
                            return;
                        }
                        if this.is_reviewing || this.is_critiquing || this.is_preparing_checkout {
                            this.is_preparing_checkout = false;
                            this.is_reviewing = false;
                            this.is_critiquing = false;
                            this.review_cancel_tx = None;
                            app_state.update(cx, |state, cx| {
                                state.set_task_status(ActiveView::PrReviewer, None);
                                cx.notify();
                            });
                            cx.notify();
                        }
                    });
                });
            })
            .detach();
    }

    pub(super) fn handle_cancel_review(&mut self, cx: &mut Context<Self>) {
        if let Some(cancel_tx) = self.review_cancel_tx.take() {
            let _ = cancel_tx.send(true);
            cx.notify();
        }
    }

    pub(super) fn reset_state(&self, cx: &App) -> ResetState {
        if self.is_reviewing
            || self.is_critiquing
            || self.is_preparing_checkout
            || !self.posting_comment_ids.is_empty()
        {
            return ResetState::NeedsConfirmation { is_running: true };
        }
        if self.active_session.is_some()
            || self.has_reviewed
            || self.has_critiqued
            || !self.comments.is_empty()
            || !self.critiqued_comments.is_empty()
        {
            return ResetState::NeedsConfirmation { is_running: false };
        }

        let (default_critic, models, models_loading) = {
            let state = self.app_state.read(cx);
            (
                state.settings.pr_reviewer.critic_enabled,
                state.copilot_models.clone(),
                state.models_loading,
            )
        };
        let phases_modified = self.phases.iter().any(|item| {
            let expected_enabled = !is_phase_model_missing(&item.phase, &models, models_loading);
            item.enabled != expected_enabled
        });

        let has_dirty_inputs = self.active_tab != PrSelectorTab::Assigned
            || !self.search_input.read(cx).value().trim().is_empty()
            || !self.manual_pr_input.read(cx).value().trim().is_empty()
            || !self.repo_path_input.read(cx).value().trim().is_empty()
            || self.selected_pr.is_some()
            || self.user_overrode_model
            || self.user_overrode_parallelism
            || self.selected_persona != "None"
            || !self
                .custom_instructions_input
                .read(cx)
                .value()
                .trim()
                .is_empty()
            || self.critic_enabled != default_critic
            || phases_modified
            || self.checkout_error.is_some()
            || self.review_error.is_some()
            || self.post_error.is_some()
            || self.status_notice.is_some()
            || self.pr_list_error.is_some();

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
                    "This will cancel the active PR operation, clean up any temporary checkout or worktree, and clear all review comments and inputs."
                } else if self
                    .active_session
                    .as_ref()
                    .is_some_and(|s| s.checkout.is_some() && !s.checkout_cleaned_up)
                {
                    "This will clean up the active PR checkout/worktree and clear all review comments, selections, and tool overrides."
                } else {
                    "This will clear the current PR review workspace, generated comments, selections, and tool overrides."
                };
                open_reset_confirm_modal(
                    "PR Reviewer",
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
        self.pr_detail_gen = self.pr_detail_gen.wrapping_add(1);
        self.review_gen = self.review_gen.wrapping_add(1);
        self.post_gen = self.post_gen.wrapping_add(1);

        let was_reviewing = if let Some(cancel_tx) = self.review_cancel_tx.take() {
            let _ = cancel_tx.send(true);
            true
        } else {
            false
        };

        if let Some(session) = self.active_session.take()
            && !session.checkout_cleaned_up
            && !was_reviewing
        {
            let pr_service = Arc::clone(&self.pr_service);
            let repo_path = session.repo_path;
            runtime().spawn(async move {
                if let Err(err) = pr_service.cleanup_checkout(&repo_path).await {
                    eprintln!("Warning: failed to clean up PR checkout on reset: {err}");
                }
            });
        }

        let (
            default_model,
            default_critic,
            default_parallelism,
            code_ready,
            models,
            models_loading,
        ) = {
            let state = self.app_state.read(cx);
            (
                normalize_default_model(&state.settings.copilot_model),
                state.settings.pr_reviewer.critic_enabled,
                resolve_effective_parallelism(None, state.settings.max_parallelism, self.cpu_count),
                is_code_source_configured(&state.settings),
                state.copilot_models.clone(),
                state.models_loading,
            )
        };

        self.search_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.manual_pr_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.repo_path_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.custom_instructions_input
            .update(cx, |input, cx| input.set_value("", window, cx));

        self.stage = ReviewerStage::Setup;
        self.selected_pr = None;
        self.loading_pr_details = false;
        self.is_preparing_checkout = false;
        self.context_expanded = false;
        self.checkout_error = None;
        self.status_notice = None;
        self.review_error = None;
        self.post_error = None;
        self.pr_list_error = None;
        self.stitch_review_warning_dismissed = false;
        self.repo_path_modified = false;
        self.show_diff_files = false;

        self.is_reviewing = false;
        self.is_critiquing = false;
        self.has_reviewed = false;
        self.has_critiqued = false;
        self.phase_progress.clear();
        self.last_status_time = None;
        self.last_usage = None;
        self.last_db_session_id = None;
        self.comments.clear();
        self.critiqued_comments.clear();
        self.collapsed_comments.clear();
        self.expanded_rejected_comments.clear();
        self.posting_comment_ids.clear();

        self.critic_enabled = default_critic;
        self.comment_view_mode = if default_critic {
            CommentViewMode::Critiqued
        } else {
            CommentViewMode::Unvalidated
        };

        self.user_overrode_model = false;
        self.selected_model = default_model.clone();
        self.model_dropdown.update(cx, |dd, cx| {
            dd.set_selected_model(default_model, window, cx);
        });

        self.user_overrode_parallelism = false;
        self.max_parallelism = default_parallelism;
        self.parallelism_slider.update(cx, |slider, cx| {
            slider.set_value(default_parallelism as f32, window, cx);
        });

        self.selected_persona = "None".to_string();
        let none_persona = "None".to_string();
        self.persona_select.update(cx, |select, cx| {
            select.set_selected_value(&none_persona, window, cx);
        });

        for item in &mut self.phases {
            item.enabled = !is_phase_model_missing(&item.phase, &models, models_loading);
        }

        if self.active_tab != PrSelectorTab::Assigned {
            self.prs_request_gen = self.prs_request_gen.wrapping_add(1);
            self.active_tab = PrSelectorTab::Assigned;
            self.pr_list.clear();
            if code_ready {
                self.load_project_prs(window, cx);
            } else {
                self.is_loading_prs = false;
            }
        }

        self.app_state.update(cx, |state, cx| {
            state.set_task_status(ActiveView::PrReviewer, None);
            state.set_task_progress(ActiveView::PrReviewer, None);
            cx.notify();
        });
        cx.notify();
    }
}
