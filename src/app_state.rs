use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::{Theme, WindowExt as _};
use gpui_kit::{App, AppContext as _, Entity, Window};

use crate::features::{
    code_explainer::CodeExplainerView,
    diagram_builder::DiagramBuilderView,
    history::UsageHistoryView,
    incident_report_assistant::IncidentReportAssistantView,
    pr_reviewer::PrReviewerView,
    settings::{SettingsTab, SettingsView},
    solution_designer::SolutionDesignerView,
    story_elaborator::StoryElaboratorView,
    story_writer::StoryWriterView,
    test_case_writer::TestCaseWriterView,
    tshirt_estimator::TShirtEstimatorView,
};
use crate::infrastructure::constants::{APP_VERSION, resolve_github_client_id};
use crate::infrastructure::copilot::CopilotService;
use crate::infrastructure::database::UsageDatabase;
use crate::infrastructure::git::GitService;
use crate::infrastructure::github_oauth::{DevicePollError, GitHubAuthService};
use crate::infrastructure::runtime::spawn_tokio;
use crate::infrastructure::settings::SettingsStore;
use crate::infrastructure::updater::{
    CheckResult, DownloadProgress, UpdateReleaseInfo, UpdateStatus, UpdaterMode, UpdaterService,
};
use crate::types::{
    AppSettings, CopilotAuthInfo, CopilotAuthStatus, CopilotModelInfo, CopilotUsage,
    GitHubLoginState, LifecycleGroup, ThemeMode, resolve_billing_multiplier,
};
use crate::ui::components::UsageToastData;
use crate::ui::components::auth_modal::open_copilot_auth_modal;

/// Identifies which singleton tool view is currently active in the workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ActiveView {
    #[default]
    TShirtEstimator,
    CodeExplainer,
    SolutionDesigner,
    DiagramBuilder,
    StoryWriter,
    TestCaseWriter,
    StoryElaborator,
    PrReviewer,
    IncidentReportAssistant,
    UsageHistory,
    Settings,
}

impl ActiveView {
    pub const LIFECYCLE_GROUPS: &'static [(LifecycleGroup, &'static [ActiveView])] = &[
        (LifecycleGroup::Planning, &[ActiveView::TShirtEstimator]),
        (
            LifecycleGroup::Analysis,
            &[
                ActiveView::CodeExplainer,
                ActiveView::DiagramBuilder,
                ActiveView::SolutionDesigner,
            ],
        ),
        (
            LifecycleGroup::Design,
            &[ActiveView::StoryWriter, ActiveView::TestCaseWriter],
        ),
        (
            LifecycleGroup::Development,
            &[ActiveView::StoryElaborator, ActiveView::PrReviewer],
        ),
        (
            LifecycleGroup::Maintenance,
            &[ActiveView::IncidentReportAssistant],
        ),
    ];

    pub const UTILITY_VIEWS: &'static [ActiveView] =
        &[ActiveView::UsageHistory, ActiveView::Settings];

    pub fn label(self) -> &'static str {
        match self {
            Self::TShirtEstimator => "T-Shirt Estimator",
            Self::CodeExplainer => "Code Explainer",
            Self::SolutionDesigner => "Solution Designer",
            Self::DiagramBuilder => "Diagram Builder",
            Self::StoryWriter => "Story Writer",
            Self::TestCaseWriter => "Test Case Writer",
            Self::StoryElaborator => "Story Elaborator",
            Self::PrReviewer => "PR Reviewer",
            Self::IncidentReportAssistant => "Incident Writer",
            Self::UsageHistory => "Usage History",
            Self::Settings => "Settings",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::TShirtEstimator => {
                "Estimate effort size (XS–XL) and implementation complexity from a local codebase."
            }
            Self::CodeExplainer => {
                "Investigate a project and document how a chosen feature works, is structured, and calculates."
            }
            Self::SolutionDesigner => {
                "Run guided grill-me sessions to design high-level solution docs organized by project and area."
            }
            Self::DiagramBuilder => {
                "Build, iterate on, and export Mermaid diagrams with AI assistance."
            }
            Self::StoryWriter => {
                "Generate structured user stories from Confluence specifications and push to your tracker."
            }
            Self::TestCaseWriter => {
                "Generate interactive test scenarios from tickets and export as Markdown or tasks."
            }
            Self::StoryElaborator => {
                "Run a multi-turn Q&A with Copilot to draft and refine an implementation plan."
            }
            Self::PrReviewer => {
                "Run parallel multi-phase local code reviews with an AI Critic evaluation pass."
            }
            Self::IncidentReportAssistant => {
                "Turn unstructured incident notes into a blameless Markdown incident report through a guided interview."
            }
            Self::UsageHistory => {
                "Inspect 30-day token telemetry, cache savings, and per-phase LLM usage."
            }
            Self::Settings => {
                "Configure theme, Git worktrees, connectors, GitHub Copilot, and custom prompts."
            }
        }
    }

    pub fn icon(self) -> LucideIcon {
        match self {
            Self::TShirtEstimator => LucideIcon::Shirt,
            Self::CodeExplainer => LucideIcon::BookOpen,
            Self::SolutionDesigner => LucideIcon::Layers,
            Self::DiagramBuilder => LucideIcon::Route,
            Self::StoryWriter => LucideIcon::FileText,
            Self::TestCaseWriter => LucideIcon::ClipboardCheck,
            Self::StoryElaborator => LucideIcon::MessageSquareText,
            Self::PrReviewer => LucideIcon::GitPullRequest,
            Self::IncidentReportAssistant => LucideIcon::TriangleAlert,
            Self::UsageHistory => LucideIcon::ChartBar,
            Self::Settings => LucideIcon::Settings,
        }
    }

    pub fn guide_key(self) -> &'static str {
        match self {
            Self::TShirtEstimator => "tshirt_estimator",
            Self::CodeExplainer => "code_explainer",
            Self::SolutionDesigner => "solution_designer",
            Self::DiagramBuilder => "diagram_builder",
            Self::StoryWriter => "story_writer",
            Self::TestCaseWriter => "test_case_writer",
            Self::StoryElaborator => "story_elaborator",
            Self::PrReviewer => "pr_reviewer",
            Self::IncidentReportAssistant => "incident_report_assistant",
            Self::UsageHistory => "usage_history",
            Self::Settings => "settings",
        }
    }
}

/// Active step state for the currently open Tool Guide walkthrough modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuideModalState {
    pub view: ActiveView,
    pub step: usize,
}

/// Global application state holding settings, Copilot status/models, and one singleton `Entity<T>` per view.
///
/// Switching `active_view` swaps which entity renders in the workspace without
/// dropping any background view or its in-flight async tasks.
pub struct AppState {
    pub active_view: Option<ActiveView>,
    pub settings_store: Arc<SettingsStore>,
    pub settings: AppSettings,
    pub github_auth: Arc<GitHubAuthService>,
    pub copilot_service: Arc<CopilotService>,
    pub git_service: Arc<GitService>,
    pub usage_db: Arc<UsageDatabase>,
    pub updater_service: Arc<UpdaterService>,
    pub update_status: UpdateStatus,
    pub last_update_check: Option<DateTime<Utc>>,
    pub copilot_auth: CopilotAuthStatus,
    pub copilot_models: Vec<CopilotModelInfo>,
    pub models_loading: bool,
    pub models_error: Option<String>,
    pub startup_auth_modal_shown: bool,
    pub auth_modal_open: bool,
    pub guide_modal_state: Option<GuideModalState>,
    pub github_login_state: GitHubLoginState,
    pub github_login_cancel: Option<tokio::sync::watch::Sender<bool>>,
    pub has_stored_github_oauth_token: bool,
    pub active_tasks: HashMap<ActiveView, String>,
    pub task_progress: HashMap<ActiveView, f32>,
    pub active_usage_toast: Option<UsageToastData>,
    /// Incremented each time a new usage toast is shown (used for auto-dismiss timers).
    pub usage_toast_seq: u64,
    pub version_updated_from: Option<String>,

    pub tshirt_estimator: Entity<TShirtEstimatorView>,
    pub code_explainer: Entity<CodeExplainerView>,
    pub solution_designer: Entity<SolutionDesignerView>,
    pub diagram_builder: Entity<DiagramBuilderView>,
    pub story_writer: Entity<StoryWriterView>,
    pub test_case_writer: Entity<TestCaseWriterView>,
    pub story_elaborator: Entity<StoryElaboratorView>,
    pub pr_reviewer: Entity<PrReviewerView>,
    pub incident_report_assistant: Entity<IncidentReportAssistantView>,
    pub usage_history: Entity<UsageHistoryView>,
    pub settings_view: Entity<SettingsView>,
}

impl AppState {
    pub fn new(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| {
            let app_state_handle = cx.entity();

            let settings_store = Arc::new(SettingsStore::new());
            let mut settings = settings_store.load();
            let github_auth = Arc::new(GitHubAuthService::new(settings_store.clone()));
            let has_stored_github_oauth_token = github_auth.has_stored_token();
            let copilot_service = Arc::new(CopilotService::new(github_auth.clone()));
            let git_service = Arc::new(GitService::new());
            let updater_service = Arc::new(UpdaterService::new());
            let update_status = match updater_service.mode() {
                UpdaterMode::Disabled { reason } => UpdateStatus::Disabled {
                    reason: reason.clone(),
                },
                _ => UpdateStatus::Idle,
            };
            let usage_db = Arc::new(UsageDatabase::new().unwrap_or_else(|err| {
                eprintln!(
                    "Warning: failed to open history.db ({err}); falling back to in-memory SQLite."
                );
                UsageDatabase::open(":memory:").expect("open in-memory SQLite fallback")
            }));

            // Check & update version status on startup
            let current_version = APP_VERSION.to_string();
            let version_updated_from = match settings.last_run_version.as_deref() {
                Some(prev) if prev != current_version => Some(prev.to_string()),
                _ => None,
            };
            if settings.last_run_version.as_deref() != Some(current_version.as_str()) {
                settings.last_run_version = Some(current_version);
                let _ = settings_store.save(&mut settings);
            }

            apply_theme(settings.theme, Some(window), cx);

            let tshirt_estimator = cx.new(|cx| {
                TShirtEstimatorView::new(
                    app_state_handle.clone(),
                    settings.copilot_model.clone(),
                    window,
                    cx,
                )
            });
            let code_explainer = cx.new(|cx| {
                CodeExplainerView::new(
                    app_state_handle.clone(),
                    &settings,
                    copilot_service.clone(),
                    git_service.clone(),
                    window,
                    cx,
                )
            });
            let solution_designer = cx.new(|cx| {
                SolutionDesignerView::new(
                    app_state_handle.clone(),
                    &settings,
                    copilot_service.clone(),
                    window,
                    cx,
                )
            });
            let diagram_builder = cx.new(|cx| {
                DiagramBuilderView::new(
                    app_state_handle.clone(),
                    &settings,
                    copilot_service.clone(),
                    window,
                    cx,
                )
            });
            let story_writer =
                cx.new(|cx| StoryWriterView::new(app_state_handle.clone(), &settings, window, cx));
            let test_case_writer = cx
                .new(|cx| TestCaseWriterView::new(app_state_handle.clone(), &settings, window, cx));
            let story_elaborator = cx.new(|cx| {
                StoryElaboratorView::new(
                    app_state_handle.clone(),
                    &settings,
                    copilot_service.clone(),
                    git_service.clone(),
                    window,
                    cx,
                )
            });
            let pr_reviewer = cx.new(|cx| {
                PrReviewerView::new(
                    app_state_handle.clone(),
                    &settings,
                    copilot_service.clone(),
                    git_service.clone(),
                    window,
                    cx,
                )
            });
            let incident_report_assistant = cx.new(|cx| {
                IncidentReportAssistantView::new(
                    app_state_handle.clone(),
                    &settings,
                    copilot_service.clone(),
                    window,
                    cx,
                )
            });
            let usage_history = cx.new(|cx| UsageHistoryView::new(usage_db.clone(), window, cx));
            let settings_view = cx.new(|cx| {
                SettingsView::new(app_state_handle, &settings, git_service.clone(), window, cx)
            });

            // 2-second delayed startup retention cleanup (pruning records older than 30 days)
            let db_for_cleanup = usage_db.clone();
            let history_for_cleanup = usage_history.clone();
            cx.spawn(async move |_, cx| {
                cx.background_executor().timer(Duration::from_secs(2)).await;
                let pruned = spawn_tokio(async move { db_for_cleanup.prune_expired_sessions() })
                    .await
                    .ok()
                    .and_then(Result::ok)
                    .unwrap_or(0);
                if pruned > 0 {
                    history_for_cleanup.update(cx, |view, cx| {
                        view.refresh_from_db(cx);
                    });
                }
            })
            .detach();

            Self {
                active_view: None,
                settings_store,
                settings,
                github_auth,
                copilot_service,
                git_service,
                usage_db,
                updater_service,
                update_status,
                last_update_check: None,
                copilot_auth: CopilotAuthStatus::Checking,
                copilot_models: Vec::new(),
                models_loading: false,
                models_error: None,
                startup_auth_modal_shown: false,
                auth_modal_open: false,
                guide_modal_state: None,
                github_login_state: GitHubLoginState::Idle,
                github_login_cancel: None,
                has_stored_github_oauth_token,
                active_tasks: HashMap::new(),
                task_progress: HashMap::new(),
                active_usage_toast: None,
                usage_toast_seq: 0,
                version_updated_from,
                tshirt_estimator,
                code_explainer,
                solution_designer,
                diagram_builder,
                story_writer,
                test_case_writer,
                story_elaborator,
                pr_reviewer,
                incident_report_assistant,
                usage_history,
                settings_view,
            }
        })
    }

    pub fn theme_mode(&self) -> ThemeMode {
        self.settings.theme
    }

    pub fn set_active_view(&mut self, view: ActiveView) {
        self.active_view = Some(view);
    }

    pub fn has_seen_tool_guide(&self, view: ActiveView) -> bool {
        let key = view.guide_key();
        self.settings
            .tool_guides
            .seen_tools
            .iter()
            .any(|seen| seen == key)
    }

    pub fn should_auto_open_tool_guide(&self, view: ActiveView) -> bool {
        self.settings.tool_guides.show_on_first_visit
            && !self.has_seen_tool_guide(view)
            && crate::ui::components::has_tool_guide(view)
            && !self.auth_modal_open
            && self.guide_modal_state.is_none()
    }

    pub fn mark_tool_guide_seen(&mut self, view: ActiveView) {
        let key = view.guide_key();
        if self.has_seen_tool_guide(view) {
            return;
        }
        self.settings.tool_guides.seen_tools.push(key.to_string());
        if let Err(err) = self.save_settings() {
            eprintln!("Warning: failed to save seen tool guide ({key}): {err}");
        }
    }

    pub fn set_show_tool_guides_on_first_visit(&mut self, enabled: bool) {
        self.settings.tool_guides.show_on_first_visit = enabled;
        if let Err(err) = self.save_settings() {
            eprintln!("Warning: failed to save tool_guides.show_on_first_visit: {err}");
        }
    }

    pub fn reset_seen_tool_guides(&mut self) {
        self.settings.tool_guides.seen_tools.clear();
        if let Err(err) = self.save_settings() {
            eprintln!("Warning: failed to reset seen tool guides: {err}");
        }
    }

    pub fn navigate_to_settings_tab(&mut self, tab: SettingsTab, cx: &mut App) {
        self.active_view = Some(ActiveView::Settings);
        self.settings_view.update(cx, |view, cx| {
            view.set_tab(tab);
            cx.notify();
        });
    }

    pub fn save_settings(&mut self) -> anyhow::Result<()> {
        self.settings_store.save(&mut self.settings)
    }

    pub fn set_theme_mode(&mut self, mode: ThemeMode, window: &mut Window, cx: &mut App) {
        self.settings.theme = mode;
        apply_theme(mode, Some(window), cx);
        if let Err(err) = self.save_settings() {
            eprintln!("Warning: failed to save theme setting: {err}");
        }
    }

    pub fn cycle_theme_mode(&mut self, window: &mut Window, cx: &mut App) {
        let next = self.settings.theme.next();
        self.set_theme_mode(next, window, cx);
    }

    pub fn set_task_status(&mut self, view: ActiveView, status: Option<String>) {
        match status {
            Some(text) => {
                self.active_tasks.insert(view, text);
            }
            None => {
                self.active_tasks.remove(&view);
                self.task_progress.remove(&view);
            }
        }
    }

    pub fn set_task_progress(&mut self, view: ActiveView, progress: Option<f32>) {
        match progress {
            Some(p) => {
                self.task_progress.insert(view, p.clamp(0.0, 1.0));
            }
            None => {
                self.task_progress.remove(&view);
            }
        }
    }

    pub fn is_task_running(&self, view: ActiveView) -> bool {
        self.active_tasks.contains_key(&view)
    }

    /// Returns the active window progress bar fraction (`0.0..=1.0`) if a task is running.
    pub fn active_window_progress(&self) -> Option<f32> {
        if self.active_tasks.is_empty() {
            return None;
        }
        if let Some(active) = self.active_view
            && let Some(&p) = self.task_progress.get(&active)
        {
            return Some(p);
        }
        if let Some(&p) = self.task_progress.values().next() {
            return Some(p);
        }
        // Indeterminate task running: show a 35% active progress bar indicator
        Some(0.35)
    }

    /// Resolves the billing multiplier for a completed session/turn using Copilot's reported
    /// multiplier first, then the cached catalog entry for the resolved or default model.
    pub fn resolve_usage_multiplier(
        &self,
        default_model: &str,
        usage: &CopilotUsage,
    ) -> Option<f64> {
        let effective_model = usage
            .model
            .as_deref()
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .unwrap_or(default_model);
        Some(resolve_billing_multiplier(
            &self.copilot_models,
            effective_model,
            usage.multiplier,
        ))
    }

    /// Persists a completed tool session and its [`CopilotUsage`] to SQLite, displays the floating
    /// **`UsageStatsToast`**, refreshes [`UsageHistoryView`], and returns the `usage_sessions.id`.
    #[allow(clippy::too_many_arguments)]
    pub fn record_completed_tool_session(
        &mut self,
        tool_name: &str,
        context_reference: Option<&str>,
        ai_output: Option<&str>,
        default_label: &str,
        default_model: &str,
        usage: &CopilotUsage,
        cx: &mut App,
    ) -> Option<i64> {
        let multiplier = self.resolve_usage_multiplier(default_model, usage);
        let session_id = match self.usage_db.log_completed_session(
            tool_name,
            context_reference,
            ai_output,
            default_label,
            default_model,
            usage,
            multiplier,
        ) {
            Ok(id) => Some(id),
            Err(err) => {
                eprintln!("Warning: failed to log usage session for {tool_name}: {err}");
                None
            }
        };

        if usage.input_tokens > 0 || usage.output_tokens > 0 {
            self.usage_toast_seq += 1;
            self.active_usage_toast = Some(UsageToastData {
                tool_name: tool_name.to_string(),
                context_reference: context_reference.map(str::to_string),
                default_label: default_label.to_string(),
                default_model: default_model.to_string(),
                default_multiplier: multiplier,
                usage: usage.clone(),
            });
        }

        self.usage_history.update(cx, |view, cx| {
            view.refresh_from_db(cx);
        });

        session_id
    }

    /// Creates or updates a multi-turn session in SQLite (used by Story Elaborator across Q&A and plan refinements).
    #[allow(clippy::too_many_arguments)]
    pub fn upsert_tool_session_usage(
        &mut self,
        existing_session_id: Option<i64>,
        tool_name: &str,
        context_reference: Option<&str>,
        ai_output: Option<&str>,
        default_label: &str,
        default_model: &str,
        usage: &CopilotUsage,
        show_toast: bool,
        cx: &mut App,
    ) -> Option<i64> {
        let multiplier = self.resolve_usage_multiplier(default_model, usage);
        let session_id = match existing_session_id {
            Some(id) => {
                if let Some(out) = ai_output {
                    let _ = self.usage_db.update_session_output(id, out);
                }
                if let Err(err) = self.usage_db.replace_session_copilot_usage(
                    id,
                    default_label,
                    default_model,
                    usage,
                    multiplier,
                ) {
                    eprintln!("Warning: failed to update session {id} usage: {err}");
                }
                Some(id)
            }
            None => self
                .usage_db
                .log_completed_session(
                    tool_name,
                    context_reference,
                    ai_output,
                    default_label,
                    default_model,
                    usage,
                    multiplier,
                )
                .ok(),
        };

        if show_toast && (usage.input_tokens > 0 || usage.output_tokens > 0) {
            self.usage_toast_seq += 1;
            self.active_usage_toast = Some(UsageToastData {
                tool_name: tool_name.to_string(),
                context_reference: context_reference.map(str::to_string),
                default_label: default_label.to_string(),
                default_model: default_model.to_string(),
                default_multiplier: multiplier,
                usage: usage.clone(),
            });
        }

        self.usage_history.update(cx, |view, cx| {
            view.refresh_from_db(cx);
        });

        session_id
    }

    pub fn record_push_for_session(&mut self, session_id: i64, text: &str, cx: &mut App) {
        if let Err(err) = self.usage_db.record_push(session_id, text) {
            eprintln!("Warning: failed to record push on session {session_id}: {err}");
        }
        self.usage_history.update(cx, |view, cx| {
            view.refresh_from_db(cx);
        });
    }

    pub fn increment_story_push_for_session(&mut self, session_id: i64, cx: &mut App) {
        if let Err(err) = self.usage_db.increment_pushed_story_count(session_id) {
            eprintln!(
                "Warning: failed to increment pushed story count on session {session_id}: {err}"
            );
        }
        self.usage_history.update(cx, |view, cx| {
            view.refresh_from_db(cx);
        });
    }

    pub fn increment_pr_comment_push_for_session(&mut self, session_id: i64, cx: &mut App) {
        if let Err(err) = self.usage_db.increment_pushed_comment_count(session_id) {
            eprintln!(
                "Warning: failed to increment pushed PR comment count on session {session_id}: {err}"
            );
        }
        self.usage_history.update(cx, |view, cx| {
            view.refresh_from_db(cx);
        });
    }

    pub fn dismiss_usage_toast(&mut self) {
        self.active_usage_toast = None;
    }

    pub fn dismiss_version_notice(&mut self) {
        self.version_updated_from = None;
    }

    /// Cancels any in-flight GitHub OAuth Device Flow polling and resets login UI state.
    pub fn cancel_github_login(&mut self) {
        if let Some(tx) = self.github_login_cancel.take() {
            let _ = tx.send(true);
        }
        self.github_login_state = GitHubLoginState::Idle;
    }

    pub fn skip_update_version(&mut self, version: String) {
        self.settings.updates.skipped_version = Some(version);
        if let Err(err) = self.save_settings() {
            eprintln!("Warning: failed to save skipped_version: {err}");
        }
        if !self.updater_service.is_disabled() {
            self.update_status = UpdateStatus::Idle;
        }
    }

    pub fn clear_skipped_update_version(&mut self) {
        self.settings.updates.skipped_version = None;
        if let Err(err) = self.save_settings() {
            eprintln!("Warning: failed to clear skipped_version: {err}");
        }
    }

    /// Returns a summary string for the Footer Status Bar if any background task is active.
    pub fn active_task_summary(&self) -> Option<String> {
        let count = self.active_tasks.len();
        if count == 0 {
            return None;
        }
        if let Some(active) = self.active_view
            && let Some(status) = self.active_tasks.get(&active)
        {
            if count == 1 {
                return Some(format!("{}: {}", active.label(), status));
            }
            return Some(format!(
                "{}: {} (+{} more)",
                active.label(),
                status,
                count - 1
            ));
        }
        let (view, status) = self.active_tasks.iter().next()?;
        if count == 1 {
            Some(format!("{}: {}", view.label(), status))
        } else {
            Some(format!(
                "{}: {} (+{} more)",
                view.label(),
                status,
                count - 1
            ))
        }
    }
}

/// Applies the selected `ThemeMode` to `gpui-kit`'s global `Theme`.
pub fn apply_theme(mode: ThemeMode, window: Option<&mut Window>, cx: &mut App) {
    match mode {
        ThemeMode::Auto => Theme::sync_system_appearance(window, cx),
        ThemeMode::Light => Theme::change(gpui_kit::component::ThemeMode::Light, window, cx),
        ThemeMode::Dark => Theme::change(gpui_kit::component::ThemeMode::Dark, window, cx),
    }
}

/// Runs `CopilotService::resolve_and_check_auth` and (when authenticated) `list_models` in the background.
pub fn refresh_copilot_status(
    app_state: Entity<AppState>,
    force_refresh_models: bool,
    open_modal_on_unauth: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let (service, github_auth) = app_state.update(cx, |state, cx| {
        state.copilot_auth = CopilotAuthStatus::Checking;
        state.models_loading = true;
        state.models_error = None;
        cx.notify();
        (state.copilot_service.clone(), state.github_auth.clone())
    });

    window
        .spawn(cx, async move |cx| {
            let service_for_auth = service.clone();
            let auth_res: Result<CopilotAuthInfo, String> =
                match spawn_tokio(async move { service_for_auth.resolve_and_check_auth().await })
                    .await
                {
                    Ok(Ok(info)) => Ok(info),
                    Ok(Err(err)) => Err(err.to_string()),
                    Err(err) => Err(err.to_string()),
                };
            let has_stored_token = github_auth.has_stored_token();

            match auth_res {
                Ok(info) if info.is_authenticated => {
                    let _ = cx.update(|window, cx| {
                        let should_close_modal = app_state.update(cx, |state, cx| {
                            state.copilot_auth = CopilotAuthStatus::Connected(info);
                            state.has_stored_github_oauth_token = has_stored_token;
                            state.github_login_cancel = None;
                            state.github_login_state = GitHubLoginState::Idle;
                            let was_open = state.auth_modal_open;
                            state.auth_modal_open = false;
                            cx.notify();
                            was_open
                        });
                        if should_close_modal {
                            window.close_dialog(cx);
                        }
                    });

                    let service_for_models = service.clone();
                    let models_res: Result<Vec<CopilotModelInfo>, String> = match spawn_tokio(
                        async move { service_for_models.list_models(force_refresh_models).await },
                    )
                    .await
                    {
                        Ok(Ok(models)) => Ok(models),
                        Ok(Err(err)) => Err(err.to_string()),
                        Err(err) => Err(err.to_string()),
                    };

                    let _ = cx.update(|_, cx| {
                        app_state.update(cx, |state, cx| {
                            state.models_loading = false;
                            match models_res {
                                Ok(models) => {
                                    state.copilot_models = models;
                                    state.models_error = None;
                                }
                                Err(err) => {
                                    state.models_error = Some(err);
                                }
                            }
                            cx.notify();
                        });
                    });
                }
                Ok(info) => {
                    let msg = info.status_message.clone();
                    let _ = cx.update(|window, cx| {
                        let should_open_modal = app_state.update(cx, |state, cx| {
                            state.has_stored_github_oauth_token = has_stored_token;
                            if matches!(state.github_login_state, GitHubLoginState::Verifying) {
                                state.github_login_state = GitHubLoginState::Failed(
                                    msg.clone().unwrap_or_else(|| {
                                        "Signed in to GitHub, but GitHub Copilot is not active for this account.".to_string()
                                    }),
                                );
                            }
                            state.copilot_auth = CopilotAuthStatus::Disconnected {
                                info: Some(info),
                                error: None,
                            };
                            state.copilot_models.clear();
                            state.models_loading = false;
                            state.models_error = msg;
                            let should_open =
                                open_modal_on_unauth && !state.startup_auth_modal_shown;
                            if should_open {
                                state.startup_auth_modal_shown = true;
                                state.auth_modal_open = true;
                            }
                            cx.notify();
                            should_open
                        });

                        if should_open_modal {
                            open_copilot_auth_modal(app_state.clone(), window, cx);
                        }
                    });
                }
                Err(err) => {
                    let _ = cx.update(|window, cx| {
                        let should_open_modal = app_state.update(cx, |state, cx| {
                            state.has_stored_github_oauth_token = has_stored_token;
                            if matches!(state.github_login_state, GitHubLoginState::Verifying) {
                                state.github_login_state = GitHubLoginState::Failed(err.clone());
                            }
                            state.copilot_auth = CopilotAuthStatus::Disconnected {
                                info: None,
                                error: Some(err.clone()),
                            };
                            state.copilot_models.clear();
                            state.models_loading = false;
                            state.models_error = Some(err);
                            let should_open =
                                open_modal_on_unauth && !state.startup_auth_modal_shown;
                            if should_open {
                                state.startup_auth_modal_shown = true;
                                state.auth_modal_open = true;
                            }
                            cx.notify();
                            should_open
                        });

                        if should_open_modal {
                            open_copilot_auth_modal(app_state.clone(), window, cx);
                        }
                    });
                }
            }
        })
        .detach();
}

/// Starts GitHub's secretless OAuth Device Flow, opens the browser, polls for authorization,
/// persists the token to OS Keychain, and re-runs `refresh_copilot_status`.
pub fn start_github_device_login(app_state: Entity<AppState>, window: &mut Window, cx: &mut App) {
    let Some(client_id) = resolve_github_client_id() else {
        app_state.update(cx, |state, cx| {
            state.github_login_state = GitHubLoginState::Failed(
                "GitHub OAuth Client ID is not configured. Set GITHUB_OAUTH_CLIENT_ID in constants.rs or STITCH_GITHUB_CLIENT_ID in the environment.".to_string(),
            );
            cx.notify();
        });
        return;
    };

    let (github_auth, cancel_rx) = app_state.update(cx, |state, cx| {
        state.cancel_github_login();
        let (tx, rx) = tokio::sync::watch::channel(false);
        state.github_login_cancel = Some(tx);
        state.github_login_state = GitHubLoginState::RequestingCode;
        cx.notify();
        (state.github_auth.clone(), rx)
    });

    window
        .spawn(cx, async move |cx| {
            let auth_for_code = github_auth.clone();
            let client_id_for_code = client_id.clone();
            let code_res = spawn_tokio(async move {
                auth_for_code
                    .oauth_client()
                    .request_device_code(&client_id_for_code, None)
                    .await
            })
            .await;

            let device = match code_res {
                Ok(Ok(device)) => device,
                Ok(Err(err)) => {
                    let _ = cx.update(|_, cx| {
                        app_state.update(cx, |state, cx| {
                            if !*cancel_rx.borrow() {
                                state.github_login_cancel = None;
                                state.github_login_state =
                                    GitHubLoginState::Failed(err.to_string());
                                cx.notify();
                            }
                        });
                    });
                    return;
                }
                Err(err) => {
                    let _ = cx.update(|_, cx| {
                        app_state.update(cx, |state, cx| {
                            if !*cancel_rx.borrow() {
                                state.github_login_cancel = None;
                                state.github_login_state =
                                    GitHubLoginState::Failed(err.to_string());
                                cx.notify();
                            }
                        });
                    });
                    return;
                }
            };

            if *cancel_rx.borrow() {
                return;
            }

            let verification_uri = device.verification_uri.clone();
            let user_code = device.user_code.clone();
            let expires_at = Utc::now() + chrono::Duration::seconds(device.expires_in as i64);

            let _ = cx.update(|_, cx| {
                app_state.update(cx, |state, cx| {
                    state.github_login_state = GitHubLoginState::AwaitingAuthorization {
                        user_code,
                        verification_uri,
                        expires_at,
                        copied: false,
                    };
                    cx.notify();
                });
            });

            let auth_for_poll = github_auth.clone();
            let poll_res = spawn_tokio(async move {
                auth_for_poll
                    .oauth_client()
                    .poll_for_token(&client_id, &device, cancel_rx)
                    .await
            })
            .await;

            match poll_res {
                Ok(Ok(token)) => {
                    if let Err(err) = github_auth.save_token(&token) {
                        let _ = cx.update(|_, cx| {
                            app_state.update(cx, |state, cx| {
                                state.github_login_cancel = None;
                                state.github_login_state = GitHubLoginState::Failed(format!(
                                    "Signed in to GitHub, but failed to store token in OS Keychain: {err}"
                                ));
                                cx.notify();
                            });
                        });
                        return;
                    }

                    let _ = cx.update(|window, cx| {
                        app_state.update(cx, |state, cx| {
                            state.github_login_cancel = None;
                            state.has_stored_github_oauth_token = true;
                            state.github_login_state = GitHubLoginState::Verifying;
                            cx.notify();
                        });
                        refresh_copilot_status(app_state.clone(), true, false, window, cx);
                    });
                }
                Ok(Err(DevicePollError::Cancelled)) => {
                    let _ = cx.update(|_, cx| {
                        app_state.update(cx, |state, cx| {
                            state.github_login_cancel = None;
                            if !matches!(state.github_login_state, GitHubLoginState::Idle) {
                                state.github_login_state = GitHubLoginState::Idle;
                            }
                            cx.notify();
                        });
                    });
                }
                Ok(Err(err)) => {
                    let _ = cx.update(|_, cx| {
                        app_state.update(cx, |state, cx| {
                            state.github_login_cancel = None;
                            state.github_login_state = GitHubLoginState::Failed(err.to_string());
                            cx.notify();
                        });
                    });
                }
                Err(err) => {
                    let _ = cx.update(|_, cx| {
                        app_state.update(cx, |state, cx| {
                            state.github_login_cancel = None;
                            state.github_login_state = GitHubLoginState::Failed(err.to_string());
                            cx.notify();
                        });
                    });
                }
            }
        })
        .detach();
}

/// Clears the stored GitHub OAuth token and re-runs `refresh_copilot_status` (falling back to CLI auth).
pub fn sign_out_github(app_state: Entity<AppState>, window: &mut Window, cx: &mut App) {
    let copilot_service = app_state.update(cx, |state, cx| {
        state.cancel_github_login();
        cx.notify();
        state.copilot_service.clone()
    });

    window
        .spawn(cx, async move |cx| {
            let _ = spawn_tokio(async move { copilot_service.sign_out_github().await }).await;
            let _ = cx.update(|window, cx| {
                app_state.update(cx, |state, cx| {
                    state.has_stored_github_oauth_token = state.github_auth.has_stored_token();
                    cx.notify();
                });
                refresh_copilot_status(app_state.clone(), true, false, window, cx);
            });
        })
        .detach();
}

/// Checks GitHub Releases for a newer Stitch version, optionally auto-downloading on Windows.
pub fn check_for_updates(
    app_state: Entity<AppState>,
    is_manual: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let (service, auto_download, skipped_version, should_skip_check) =
        app_state.update(cx, |state, cx| {
            if state.updater_service.is_disabled() {
                return (state.updater_service.clone(), false, None, true);
            }
            let busy = matches!(
                state.update_status,
                UpdateStatus::Checking
                    | UpdateStatus::Downloading { .. }
                    | UpdateStatus::Installing { .. }
            ) || (!is_manual
                && matches!(state.update_status, UpdateStatus::ReadyToInstall { .. }));
            if busy {
                return (state.updater_service.clone(), false, None, true);
            }
            if is_manual {
                state.update_status = UpdateStatus::Checking;
                cx.notify();
            }
            (
                state.updater_service.clone(),
                state.settings.updates.auto_download,
                state.settings.updates.skipped_version.clone(),
                false,
            )
        });

    if should_skip_check {
        return;
    }

    window
        .spawn(cx, async move |cx| {
            let service_for_check = service.clone();
            let result = match spawn_tokio(
                async move { service_for_check.check_for_update().await },
            )
            .await
            {
                Ok(res) => res,
                Err(err) => Err(anyhow::anyhow!("update check task failed: {err}")),
            };

            let checked_at = Utc::now();
            let mut auto_download_target: Option<UpdateReleaseInfo> = None;

            let _ = cx.update(|window, cx| {
                app_state.update(cx, |state, cx| {
                    state.last_update_check = Some(checked_at);
                    match result {
                        Ok(CheckResult::UpToDate) => {
                            state.update_status = UpdateStatus::UpToDate { checked_at };
                        }
                        Ok(CheckResult::UpdateAvailable(info)) => {
                            let is_skipped = !is_manual
                                && skipped_version.as_deref() == Some(info.version.as_str());
                            if is_skipped {
                                state.update_status = UpdateStatus::UpToDate { checked_at };
                            } else {
                                let can_auto_install =
                                    service.can_auto_install() && info.asset.is_some();
                                if can_auto_install && auto_download {
                                    auto_download_target = Some(info);
                                } else {
                                    state.update_status = UpdateStatus::Available {
                                        info,
                                        can_auto_install,
                                    };
                                }
                            }
                        }
                        Err(err) => {
                            if is_manual {
                                state.update_status = UpdateStatus::Error {
                                    message: err.to_string(),
                                    info: None,
                                    checked_at,
                                };
                            } else {
                                eprintln!("[updater] Background update check failed: {err}");
                                if matches!(state.update_status, UpdateStatus::Checking) {
                                    state.update_status = UpdateStatus::Idle;
                                }
                            }
                        }
                    }
                    cx.notify();
                });

                if let Some(info) = auto_download_target {
                    download_update(app_state.clone(), info, window, cx);
                }
            });
        })
        .detach();
}

/// Streams and SHA-256-verifies the platform installer into the local updates cache.
pub fn download_update(
    app_state: Entity<AppState>,
    info: UpdateReleaseInfo,
    window: &mut Window,
    cx: &mut App,
) {
    let service = app_state.update(cx, |state, cx| {
        if matches!(
            state.update_status,
            UpdateStatus::Downloading { .. } | UpdateStatus::Installing { .. }
        ) {
            return None;
        }
        state.update_status = UpdateStatus::Downloading {
            info: info.clone(),
            downloaded_bytes: 0,
            total_bytes: info.asset.as_ref().and_then(|a| a.size),
        };
        cx.notify();
        Some(state.updater_service.clone())
    });

    let Some(service) = service else {
        return;
    };

    let (progress_tx, mut progress_rx) = tokio::sync::mpsc::unbounded_channel::<DownloadProgress>();
    let info_for_progress = info.clone();
    let app_state_for_progress = app_state.clone();

    window
        .spawn(cx, async move |cx| {
            while let Some(progress) = progress_rx.recv().await {
                let _ = cx.update(|_, cx| {
                    app_state_for_progress.update(cx, |state, cx| {
                        if matches!(state.update_status, UpdateStatus::Downloading { .. }) {
                            state.update_status = UpdateStatus::Downloading {
                                info: info_for_progress.clone(),
                                downloaded_bytes: progress.downloaded_bytes,
                                total_bytes: progress.total_bytes,
                            };
                            cx.notify();
                        }
                    });
                });
            }
        })
        .detach();

    window
        .spawn(cx, async move |cx| {
            let info_for_dl = info.clone();
            let result = match spawn_tokio(async move {
                service.download_and_verify(&info_for_dl, progress_tx).await
            })
            .await
            {
                Ok(res) => res,
                Err(err) => Err(anyhow::anyhow!("update download task failed: {err}")),
            };

            let _ = cx.update(|_, cx| {
                app_state.update(cx, |state, cx| {
                    match result {
                        Ok(installer_path) => {
                            state.update_status = UpdateStatus::ReadyToInstall {
                                info,
                                installer_path,
                            };
                        }
                        Err(err) => {
                            state.update_status = UpdateStatus::Error {
                                message: err.to_string(),
                                info: Some(info),
                                checked_at: Utc::now(),
                            };
                        }
                    }
                    cx.notify();
                });
            });
        })
        .detach();
}

/// Stops Copilot runtime processes, launches the verified silent NSIS installer, and quits Stitch.
pub fn install_ready_update(app_state: Entity<AppState>, window: &mut Window, cx: &mut App) {
    let ready = app_state.update(cx, |state, cx| {
        if let UpdateStatus::ReadyToInstall {
            info,
            installer_path,
        } = &state.update_status
        {
            let info = info.clone();
            let installer_path = installer_path.clone();
            let copilot_service = state.copilot_service.clone();
            let updater_service = state.updater_service.clone();
            state.update_status = UpdateStatus::Installing { info: info.clone() };
            cx.notify();
            Some((info, installer_path, copilot_service, updater_service))
        } else {
            None
        }
    });

    let Some((info, installer_path, copilot_service, updater_service)) = ready else {
        return;
    };

    let Some(expected_sha256) = info.asset.as_ref().map(|a| a.sha256.clone()) else {
        app_state.update(cx, |state, cx| {
            state.update_status = UpdateStatus::Error {
                message: "Missing installer checksum metadata.".to_string(),
                info: Some(info),
                checked_at: Utc::now(),
            };
            cx.notify();
        });
        return;
    };

    window
        .spawn(cx, async move |cx| {
            let result = match spawn_tokio(async move {
                copilot_service.shutdown().await;
                updater_service.spawn_windows_installer(&installer_path, &expected_sha256)
            })
            .await
            {
                Ok(res) => res,
                Err(err) => Err(anyhow::anyhow!("update install task failed: {err}")),
            };

            let _ = cx.update(|_, cx| match result {
                Ok(()) => {
                    cx.quit();
                }
                Err(err) => {
                    app_state.update(cx, |state, cx| {
                        state.update_status = UpdateStatus::Error {
                            message: err.to_string(),
                            info: Some(info),
                            checked_at: Utc::now(),
                        };
                        cx.notify();
                    });
                }
            });
        })
        .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifecycle_groups_follow_sdlc_phases_and_tool_order() {
        let labels: Vec<&str> = ActiveView::LIFECYCLE_GROUPS
            .iter()
            .map(|(group, _)| group.label())
            .collect();
        assert_eq!(
            labels,
            vec![
                "PLANNING",
                "ANALYSIS",
                "DESIGN",
                "DEVELOPMENT",
                "MAINTENANCE"
            ]
        );

        assert_eq!(
            ActiveView::LIFECYCLE_GROUPS,
            &[
                (LifecycleGroup::Planning, &[ActiveView::TShirtEstimator][..]),
                (
                    LifecycleGroup::Analysis,
                    &[
                        ActiveView::CodeExplainer,
                        ActiveView::DiagramBuilder,
                        ActiveView::SolutionDesigner,
                    ][..]
                ),
                (
                    LifecycleGroup::Design,
                    &[ActiveView::StoryWriter, ActiveView::TestCaseWriter][..]
                ),
                (
                    LifecycleGroup::Development,
                    &[ActiveView::StoryElaborator, ActiveView::PrReviewer][..]
                ),
                (
                    LifecycleGroup::Maintenance,
                    &[ActiveView::IncidentReportAssistant][..]
                ),
            ]
        );
    }
}
