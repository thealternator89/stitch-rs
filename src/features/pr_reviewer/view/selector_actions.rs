use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::{App, Context, Window};

use crate::features::pr_reviewer::phase_loader::{
    load_phases_from_disk, open_directory_in_os, pr_reviewer_root_dir,
};
use crate::features::pr_reviewer::service::{
    VerifiedRepoPath, pr_lookup_identifier, verify_repo_path,
};
use crate::infrastructure::providers::build_code_review_provider;
use crate::infrastructure::runtime::{runtime, spawn_tokio};
use crate::types::{AppSettings, CopilotModelInfo, PrMetadata};
use crate::ui::components::browse_single_directory;

use super::PrReviewerView;
use super::state::{
    CommentViewMode, PhaseChecklistItem, PrSelectorTab, ReviewerStage, is_phase_model_missing,
    lookup_remembered_repo_path, pr_author_key,
};

impl PrReviewerView {
    pub(super) fn reconcile_phase_models(
        &mut self,
        models: &[CopilotModelInfo],
        models_loading: bool,
    ) {
        if models_loading || models.is_empty() {
            return;
        }
        for item in &mut self.phases {
            if is_phase_model_missing(&item.phase, models, models_loading) {
                item.enabled = false;
            }
        }
    }

    pub(super) fn reload_phases(&mut self, cx: &mut Context<Self>) {
        let (models, models_loading) = {
            let state = self.app_state.read(cx);
            (state.copilot_models.clone(), state.models_loading)
        };
        self.phases = load_phases_from_disk()
            .into_iter()
            .map(|phase| {
                let enabled = !is_phase_model_missing(&phase, &models, models_loading);
                PhaseChecklistItem { phase, enabled }
            })
            .collect();
        self.status_notice = Some(format!(
            "Loaded {} review phase(s) from {}",
            self.phases.len(),
            pr_reviewer_root_dir().join("phases").display()
        ));
        cx.notify();
    }

    pub(super) fn open_phases_folder(&mut self, cx: &mut Context<Self>) {
        let phases_dir = pr_reviewer_root_dir().join("phases");
        if let Err(err) = open_directory_in_os(&phases_dir) {
            self.checkout_error = Some(format!(
                "Failed to open {}: {err}",
                phases_dir.display()
            ));
            cx.notify();
        }
    }

    pub(super) fn switch_selector_tab(
        &mut self,
        tab: PrSelectorTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.active_tab == tab {
            return;
        }
        self.active_tab = tab;
        self.pr_list_error = None;
        if tab != PrSelectorTab::Manual {
            self.load_project_prs(window, cx);
        } else {
            cx.notify();
        }
    }

    pub(super) fn load_project_prs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(search_type) = self.active_tab.as_search_type() else {
            return;
        };
        let settings = self.app_state.read(cx).settings.clone();

        self.prs_request_gen = self.prs_request_gen.wrapping_add(1);
        let request_gen = self.prs_request_gen;
        self.is_loading_prs = true;
        self.initial_prs_loaded = true;
        self.pr_list_error = None;
        cx.notify();

        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let res = spawn_tokio(async move {
                    let provider = build_code_review_provider(&settings)?;
                    provider.get_project_prs(search_type).await
                })
                .await;

                let _ = cx.update(|_, cx| {
                    view.update(cx, |this, cx| {
                        if this.prs_request_gen != request_gen {
                            return;
                        }
                        this.is_loading_prs = false;
                        match res {
                            Ok(Ok(prs)) => {
                                this.pr_list = prs;
                                this.pr_list_error = None;
                            }
                            Ok(Err(err)) | Err(err) => {
                                this.pr_list.clear();
                                this.pr_list_error = Some(err.to_string());
                            }
                        }
                        cx.notify();
                    });
                });
            })
            .detach();
    }

    pub(super) fn handle_manual_pr_submit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let raw_input = self.manual_pr_input.read(cx).value().trim().to_string();
        if raw_input.is_empty() || self.is_loading_prs {
            return;
        }

        let settings = self.app_state.read(cx).settings.clone();
        let current_repo_raw = self.repo_path_input.read(cx).value().trim().to_string();
        let git = Arc::clone(&self.git_service);

        self.prs_request_gen = self.prs_request_gen.wrapping_add(1);
        let request_gen = self.prs_request_gen;
        self.is_loading_prs = true;
        self.pr_list_error = None;
        self.checkout_error = None;
        cx.notify();

        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                let res = spawn_tokio(async move {
                    let provider = build_code_review_provider(&settings)?;
                    let remote_url = if !current_repo_raw.is_empty() {
                        git.get_remote_url(PathBuf::from(current_repo_raw).as_path())
                            .await
                    } else {
                        None
                    };
                    provider
                        .get_pr_details(&raw_input, remote_url.as_deref())
                        .await
                })
                .await;

                let _ = cx.update(|window, cx| {
                    view.update(cx, |this, cx| {
                        if this.prs_request_gen != request_gen {
                            return;
                        }
                        this.is_loading_prs = false;
                        match res {
                            Ok(Ok(pr)) => {
                                this.select_pr(pr, false, window, cx);
                            }
                            Ok(Err(err)) | Err(err) => {
                                this.pr_list_error = Some(err.to_string());
                                cx.notify();
                            }
                        }
                    });
                });
            })
            .detach();
    }

    fn apply_remembered_author_persona(
        &mut self,
        pr: &PrMetadata,
        settings: &AppSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let author_key = pr_author_key(pr);
        let remembered = if author_key.is_empty() {
            None
        } else {
            settings.author_personas.get(&author_key).or_else(|| {
                settings
                    .author_personas
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(&author_key))
                    .map(|(_, v)| v)
            })
        };

        let chosen = match remembered {
            Some(name)
                if name == "None" || self.personas.iter().any(|p| p.name == *name) =>
            {
                name.clone()
            }
            _ => "None".to_string(),
        };

        self.selected_persona = chosen.clone();
        self.persona_select.update(cx, |select, cx| {
            select.set_selected_value(&chosen, window, cx);
        });
    }

    pub(super) fn select_pr(
        &mut self,
        pr: PrMetadata,
        fetch_full_details: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
                    eprintln!("Warning: failed to clean up PR checkout on PR switch: {err}");
                }
            });
        }
        self.review_gen = self.review_gen.wrapping_add(1);
        self.post_gen = self.post_gen.wrapping_add(1);

        let needs_details = fetch_full_details
            || pr.source_branch.trim().is_empty()
            || pr.target_branch.trim().is_empty();
        let has_pr_lookup = !pr.id.trim().is_empty()
            || pr.url.as_deref().is_some_and(|u| !u.trim().is_empty());
        let initial_author_key = pr_author_key(&pr);

        let (remembered_path, settings) = {
            let state = self.app_state.read(cx);
            let mapped = lookup_remembered_repo_path(&state.settings, &pr.repository_name);
            (mapped, state.settings.clone())
        };

        self.selected_pr = Some(pr.clone());
        self.stage = ReviewerStage::Setup;
        self.is_preparing_checkout = false;
        self.context_expanded = false;
        self.repo_path_modified = false;
        self.checkout_error = None;
        self.status_notice = None;
        self.comments.clear();
        self.critiqued_comments.clear();
        self.collapsed_comments.clear();
        self.expanded_rejected_comments.clear();
        self.posting_comment_ids.clear();
        self.phase_progress.clear();
        self.last_status_time = None;
        self.last_usage = None;
        self.last_db_session_id = None;
        self.review_error = None;
        self.post_error = None;
        self.is_reviewing = false;
        self.is_critiquing = false;
        self.has_reviewed = false;
        self.has_critiqued = false;
        self.comment_view_mode = if self.critic_enabled {
            CommentViewMode::Critiqued
        } else {
            CommentViewMode::Unvalidated
        };
        self.show_diff_files = false;

        self.apply_remembered_author_persona(&pr, &settings, window, cx);

        self.repo_path_input.update(cx, |input, cx| {
            let val = remembered_path
                .as_ref()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();
            input.set_value(val, window, cx);
        });

        self.pr_detail_gen = self.pr_detail_gen.wrapping_add(1);
        if needs_details && has_pr_lookup {
            let detail_gen = self.pr_detail_gen;
            self.loading_pr_details = true;
            cx.notify();

            let pr_for_details = pr.clone();
            let settings_for_details = settings.clone();
            let view = cx.entity();
            window
                .spawn(cx, async move |cx| {
                    let res = spawn_tokio(async move {
                        let provider = build_code_review_provider(&settings_for_details)?;
                        let lookup = pr_lookup_identifier(provider.as_ref(), &pr_for_details, None);
                        if lookup.is_empty() {
                            anyhow::bail!("PR identifier is empty.");
                        }
                        provider.get_pr_details(lookup, None).await
                    })
                    .await;

                    let _ = cx.update(|window, cx| {
                        view.update(cx, |this, cx| {
                            if this.pr_detail_gen != detail_gen {
                                return;
                            }
                            this.loading_pr_details = false;
                            match res {
                                Ok(Ok(full_pr)) => {
                                    if pr_author_key(&full_pr) != initial_author_key {
                                        let current_settings =
                                            this.app_state.read(cx).settings.clone();
                                        this.apply_remembered_author_persona(
                                            &full_pr,
                                            &current_settings,
                                            window,
                                            cx,
                                        );
                                    }
                                    this.selected_pr = Some(full_pr);
                                }
                                Ok(Err(err)) => {
                                    eprintln!("Warning: failed to fetch full PR details: {err}");
                                }
                                Err(err) => {
                                    eprintln!("Warning: PR detail fetch task failed: {err}");
                                }
                            }
                            cx.notify();
                        });
                    });
                })
                .detach();
        } else {
            self.loading_pr_details = false;
            cx.notify();
        }
    }

    pub(super) fn browse_repo_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_reviewing {
            return;
        }
        let git = Arc::clone(&self.git_service);
        let view = cx.entity();
        browse_single_directory(
            "Select Locally Cloned Repository Directory",
            window,
            cx,
            move |selected, window, cx| {
                window
                    .spawn(cx, async move |cx| {
                        let selected_for_verify = selected.clone();
                        let verified = spawn_tokio(async move {
                            verify_repo_path(&git, &selected_for_verify).await
                        })
                        .await
                        .unwrap_or(VerifiedRepoPath {
                            path: selected,
                            was_modified: false,
                        });

                        let _ = cx.update(|window, cx| {
                            view.update(cx, |this, cx| {
                                let path_str = verified.path.to_string_lossy().to_string();
                                this.repo_path_input.update(cx, |input, cx| {
                                    input.set_value(path_str, window, cx);
                                });
                                this.repo_path_modified = verified.was_modified;
                                this.checkout_error = None;
                                cx.notify();
                            });
                        });
                    })
                    .detach();
            },
        );
    }

    pub(super) fn handle_cleanup_checkout(&mut self, cx: &mut Context<Self>) {
        if self.is_reviewing {
            return;
        }
        let Some(session) = self.active_session.clone() else {
            return;
        };
        let Some(checkout) = session.checkout.as_ref() else {
            return;
        };
        let using_worktree = checkout.using_worktree;
        let repo_path = session.repo_path.clone();
        let pr_service = Arc::clone(&self.pr_service);
        let view = cx.entity();
        let run_gen = self.review_gen;

        cx.spawn(async move |_, cx| {
            let res =
                spawn_tokio(async move { pr_service.cleanup_checkout(&repo_path).await })
                    .await;

            view.update(cx, |this, cx| {
                if this.review_gen != run_gen {
                    return;
                }
                match res {
                    Ok(Ok(())) => {
                        if let Some(ref mut active) = this.active_session {
                            active.checkout_cleaned_up = true;
                        }
                        this.checkout_error = None;
                        this.status_notice = Some(if using_worktree {
                            "Removed temporary PR worktree.".to_string()
                        } else {
                            "Restored repository to previous branch/ref.".to_string()
                        });
                    }
                    Ok(Err(err)) | Err(err) => {
                        this.checkout_error = Some(err.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn toggle_group(&mut self, group_name: &str, checked: bool, cx: &mut Context<Self>) {
        let (models, models_loading) = {
            let state = self.app_state.read(cx);
            (state.copilot_models.clone(), state.models_loading)
        };
        for item in &mut self.phases {
            let item_group = if item.phase.group.trim().is_empty() {
                "Ungrouped"
            } else {
                item.phase.group.as_str()
            };
            if item_group == group_name {
                let missing = is_phase_model_missing(&item.phase, &models, models_loading);
                item.enabled = if missing { false } else { checked };
            }
        }
        cx.notify();
    }

    pub(super) fn toggle_phase(&mut self, index: usize, checked: bool, cx: &mut Context<Self>) {
        let (models, models_loading) = {
            let state = self.app_state.read(cx);
            (state.copilot_models.clone(), state.models_loading)
        };
        if let Some(item) = self.phases.get_mut(index) {
            let missing = is_phase_model_missing(&item.phase, &models, models_loading);
            item.enabled = if missing { false } else { checked };
            cx.notify();
        }
    }

    pub(super) fn toggle_critic(&mut self, checked: bool, cx: &mut Context<Self>) {
        self.critic_enabled = checked;
        self.app_state.update(cx, |state, cx| {
            state.settings.pr_reviewer.critic_enabled = checked;
            let _ = state.save_settings();
            cx.notify();
        });
        cx.notify();
    }

    pub(super) fn filtered_prs(&self, cx: &App) -> Vec<PrMetadata> {
        let q = self.search_input.read(cx).value().trim().to_ascii_lowercase();
        if q.is_empty() {
            return self.pr_list.clone();
        }
        self.pr_list
            .iter()
            .filter(|pr| {
                pr.title.to_ascii_lowercase().contains(&q)
                    || pr.id.to_ascii_lowercase().contains(&q)
                    || pr.repository_name.to_ascii_lowercase().contains(&q)
                    || pr.author.to_ascii_lowercase().contains(&q)
            })
            .cloned()
            .collect()
    }
}
