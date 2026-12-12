use std::path::PathBuf;

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::Theme;
use gpui_kit::component::select::SelectItem;
use gpui_kit::{Hsla, SharedString, hsla};

use crate::features::pr_reviewer::service::{
    CheckoutError, CheckoutResult, PrCriticStreamEvent, PrReviewStreamEvent, VerifiedRepoPath,
};
use crate::types::{
    AppSettings, CopilotModelInfo, PhaseProgress, PhaseRunStatus, PrDiffFile, PrDiffStatus,
    PrMetadata, PrSearchType, ReviewPersona, ReviewPhase,
};

pub(super) const CHECKOUT_PHASE_ID: &str = "checkout-phase";
pub(super) const CRITIC_PHASE_ID: &str = "critic-phase";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum ReviewerStage {
    #[default]
    Setup,
    Workspace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum CommentViewMode {
    #[default]
    Critiqued,
    Unvalidated,
}

#[derive(Debug, Clone)]
pub(super) enum ReviewPipelineEvent {
    CheckoutStatus(String),
    CheckoutCompleted {
        verified: VerifiedRepoPath,
        checkout: CheckoutResult,
    },
    CheckoutFailed(CheckoutError),
    Review(PrReviewStreamEvent),
    CriticStarted,
    Critic(PrCriticStreamEvent),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum PrSelectorTab {
    #[default]
    Assigned,
    Created,
    All,
    Manual,
}

impl PrSelectorTab {
    pub(super) const ALL: &'static [Self] =
        &[Self::Assigned, Self::Created, Self::All, Self::Manual];

    pub(super) fn id(self) -> &'static str {
        match self {
            Self::Assigned => "pr-tab-assigned",
            Self::Created => "pr-tab-created",
            Self::All => "pr-tab-all",
            Self::Manual => "pr-tab-manual",
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Assigned => "Assigned to Me",
            Self::Created => "Created by Me",
            Self::All => "All Active PRs",
            Self::Manual => "Manual ID/URL",
        }
    }

    pub(super) fn as_search_type(self) -> Option<PrSearchType> {
        match self {
            Self::Assigned => Some(PrSearchType::Assigned),
            Self::Created => Some(PrSearchType::Created),
            Self::All => Some(PrSearchType::All),
            Self::Manual => None,
        }
    }
}

#[derive(Clone)]
pub(super) struct PersonaOption {
    pub(super) value: String,
    pub(super) label: SharedString,
}

impl SelectItem for PersonaOption {
    type Value = String;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn value(&self) -> &Self::Value {
        &self.value
    }
}

pub(super) fn build_persona_options(personas: &[ReviewPersona]) -> Vec<PersonaOption> {
    let mut opts = Vec::with_capacity(personas.len() + 1);
    opts.push(PersonaOption {
        value: "None".to_string(),
        label: SharedString::from("None (Default)"),
    });
    for p in personas {
        opts.push(PersonaOption {
            value: p.name.clone(),
            label: SharedString::from(p.name.clone()),
        });
    }
    opts
}

pub(super) fn pr_author_key(pr: &PrMetadata) -> String {
    let unique = pr.author_unique_name.trim();
    if !unique.is_empty() {
        return unique.to_string();
    }
    pr.author.trim().to_string()
}

pub(super) fn compute_phase_progress_fraction(phases: &[PhaseProgress]) -> f32 {
    if phases.is_empty() {
        return 0.0;
    }
    let done = phases
        .iter()
        .filter(|p| {
            matches!(
                p.status,
                PhaseRunStatus::Completed | PhaseRunStatus::Skipped
            )
        })
        .count();
    (done as f32 / phases.len() as f32).clamp(0.05, 1.0)
}

#[derive(Debug, Clone)]
pub(super) struct PhaseChecklistItem {
    pub(super) phase: ReviewPhase,
    pub(super) enabled: bool,
}

#[derive(Debug, Clone)]
pub(super) struct SessionCheckoutInfo {
    pub(super) commit_sha: String,
    pub(super) effective_repo_path: PathBuf,
    pub(super) diff_files: Vec<PrDiffFile>,
    pub(super) using_worktree: bool,
}

#[derive(Debug, Clone)]
pub(super) struct ActiveReviewSession {
    pub(super) pr: PrMetadata,
    pub(super) repo_path: PathBuf,
    pub(super) checkout: Option<SessionCheckoutInfo>,
    pub(super) checkout_cleaned_up: bool,
    pub(super) model: String,
    pub(super) parallelism: usize,
    pub(super) persona: String,
    pub(super) custom_instructions: String,
}

pub(super) struct PhaseGroupEntry {
    pub(super) original_index: usize,
    pub(super) item: PhaseChecklistItem,
    pub(super) model_missing: bool,
    pub(super) matched_model_name: Option<String>,
}

pub(super) struct RenderedPhaseGroup {
    pub(super) name: String,
    pub(super) items: Vec<PhaseGroupEntry>,
    pub(super) selectable_count: usize,
    pub(super) all_checked: bool,
    pub(super) some_checked: bool,
}

pub(super) fn group_phases_for_render(
    phases: &[PhaseChecklistItem],
    models: &[CopilotModelInfo],
    models_loading: bool,
) -> Vec<RenderedPhaseGroup> {
    let mut groups: Vec<RenderedPhaseGroup> = Vec::new();
    for (idx, item) in phases.iter().enumerate() {
        let group_name = if item.phase.group.trim().is_empty() {
            "Ungrouped".to_string()
        } else {
            item.phase.group.clone()
        };
        let missing = is_phase_model_missing(&item.phase, models, models_loading);
        let matched_model_name = item.phase.model.as_deref().and_then(|pm| {
            models
                .iter()
                .find(|m| m.id.eq_ignore_ascii_case(pm))
                .map(|m| m.name.clone())
        });
        let entry = PhaseGroupEntry {
            original_index: idx,
            item: item.clone(),
            model_missing: missing,
            matched_model_name,
        };
        if let Some(g) = groups.iter_mut().find(|g| g.name == group_name) {
            g.items.push(entry);
        } else {
            groups.push(RenderedPhaseGroup {
                name: group_name,
                items: vec![entry],
                selectable_count: 0,
                all_checked: false,
                some_checked: false,
            });
        }
    }

    for g in &mut groups {
        let selectable: Vec<&PhaseGroupEntry> =
            g.items.iter().filter(|e| !e.model_missing).collect();
        g.selectable_count = selectable.len();
        let enabled_count = selectable.iter().filter(|e| e.item.enabled).count();
        g.all_checked = !selectable.is_empty() && enabled_count == selectable.len();
        g.some_checked = enabled_count > 0 && enabled_count < selectable.len();
    }
    groups
}

pub(super) fn is_phase_model_missing(
    phase: &ReviewPhase,
    models: &[CopilotModelInfo],
    models_loading: bool,
) -> bool {
    let Some(ref pm) = phase.model else {
        return false;
    };
    if models_loading || models.is_empty() {
        return false;
    }
    !models.iter().any(|m| m.id.eq_ignore_ascii_case(pm))
}

pub(super) fn is_code_source_configured(settings: &AppSettings) -> bool {
    match settings.sources.code.as_str() {
        "azureDevOps" => settings.connectors.is_azure_configured(),
        "github" => settings.connectors.is_github_configured(),
        _ => false,
    }
}

pub(super) fn lookup_remembered_repo_path(
    settings: &AppSettings,
    repo_name: &str,
) -> Option<PathBuf> {
    let clean = repo_name.trim();
    if clean.is_empty() {
        return None;
    }
    if let Some(exact) = settings.repo_paths.get(clean) {
        return Some(exact.clone());
    }
    settings
        .repo_paths
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(clean))
        .map(|(_, v)| v.clone())
}

pub(super) fn diff_status_style(status: PrDiffStatus, theme: &Theme) -> (LucideIcon, Hsla) {
    let green = hsla(152.0 / 360.0, 0.76, 0.40, 1.0);
    let amber = hsla(38.0 / 360.0, 0.92, 0.50, 1.0);
    let red = hsla(0.0, 0.78, 0.55, 1.0);
    match status {
        PrDiffStatus::Added => (LucideIcon::FilePlus, green),
        PrDiffStatus::Deleted => (LucideIcon::FileMinus, red),
        PrDiffStatus::Modified => (LucideIcon::FileDiff, amber),
        PrDiffStatus::Renamed => (LucideIcon::ArrowRight, theme.primary),
        PrDiffStatus::TypeChanged | PrDiffStatus::Unknown => {
            (LucideIcon::FileCode, theme.muted_foreground)
        }
    }
}

pub(super) fn format_path_label(file: &str, line: Option<usize>) -> String {
    match line {
        Some(l) => format!("{file}:{l}"),
        None => file.to_string(),
    }
}

pub(super) fn split_display_path(file: &str, line: Option<usize>) -> (Option<String>, String) {
    if let Some(sep_idx) = file.rfind(['/', '\\'])
        && sep_idx > 0
        && sep_idx + 1 < file.len()
    {
        return (
            Some(file[..sep_idx].to_string()),
            format_path_label(&file[sep_idx..], line),
        );
    }
    (None, format_path_label(file, line))
}

pub(super) fn update_stitch_review_running_state(
    running: &mut bool,
    warning_dismissed: &mut bool,
    next_running: bool,
) -> bool {
    if *running == next_running {
        return false;
    }
    *running = next_running;
    if !next_running {
        *warning_dismissed = false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_phase(id: &str, status: PhaseRunStatus) -> PhaseProgress {
        PhaseProgress {
            id: id.to_string(),
            title: id.to_string(),
            group: String::new(),
            status,
            status_text: None,
            reason: None,
            comment_count: 0,
        }
    }

    #[test]
    fn compute_phase_progress_fraction_tracks_checkout_phases_and_completion() {
        assert!((compute_phase_progress_fraction(&[]) - 0.0).abs() < f32::EPSILON);

        let initial = vec![
            make_phase(CHECKOUT_PHASE_ID, PhaseRunStatus::Running),
            make_phase("p1", PhaseRunStatus::Pending),
            make_phase("p2", PhaseRunStatus::Pending),
            make_phase(CRITIC_PHASE_ID, PhaseRunStatus::Pending),
        ];
        assert!((compute_phase_progress_fraction(&initial) - 0.05).abs() < f32::EPSILON);

        let after_checkout = vec![
            make_phase(CHECKOUT_PHASE_ID, PhaseRunStatus::Completed),
            make_phase("p1", PhaseRunStatus::Running),
            make_phase("p2", PhaseRunStatus::Skipped),
            make_phase(CRITIC_PHASE_ID, PhaseRunStatus::Pending),
        ];
        assert!((compute_phase_progress_fraction(&after_checkout) - 0.5).abs() < f32::EPSILON);

        let all_done = vec![
            make_phase(CHECKOUT_PHASE_ID, PhaseRunStatus::Completed),
            make_phase("p1", PhaseRunStatus::Completed),
            make_phase("p2", PhaseRunStatus::Skipped),
            make_phase(CRITIC_PHASE_ID, PhaseRunStatus::Completed),
        ];
        assert!((compute_phase_progress_fraction(&all_done) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn format_path_label_handles_optional_line_suffix() {
        assert_eq!(
            format_path_label(
                "packages/billing-service/src/handlers/CreateInvoiceHandler.cs",
                None
            ),
            "packages/billing-service/src/handlers/CreateInvoiceHandler.cs"
        );
        assert_eq!(
            format_path_label(
                "packages/billing-service/src/handlers/CreateInvoiceHandler.cs",
                Some(142)
            ),
            "packages/billing-service/src/handlers/CreateInvoiceHandler.cs:142"
        );
    }

    #[test]
    fn split_display_path_preserves_directory_prefix_and_filename_tail() {
        assert_eq!(
            split_display_path(
                "packages/billing-service/src/handlers/CreateInvoiceHandler.cs",
                None
            ),
            (
                Some("packages/billing-service/src/handlers".to_string()),
                "/CreateInvoiceHandler.cs".to_string(),
            )
        );
        assert_eq!(
            split_display_path(
                "packages/billing-service/src/handlers/CreateInvoiceHandler.cs",
                Some(142)
            ),
            (
                Some("packages/billing-service/src/handlers".to_string()),
                "/CreateInvoiceHandler.cs:142".to_string(),
            )
        );
        assert_eq!(
            split_display_path("Cargo.toml", None),
            (None, "Cargo.toml".to_string())
        );
        assert_eq!(
            split_display_path("Cargo.toml", Some(12)),
            (None, "Cargo.toml:12".to_string())
        );
        assert_eq!(
            split_display_path("/Cargo.toml", None),
            (None, "/Cargo.toml".to_string())
        );
        assert_eq!(
            split_display_path(r"packages\billing\src\handler.rs", Some(7)),
            (
                Some(r"packages\billing\src".to_string()),
                r"\handler.rs:7".to_string(),
            )
        );
        assert_eq!(
            split_display_path("src/dir/", None),
            (None, "src/dir/".to_string())
        );
    }

    #[test]
    fn update_stitch_review_running_state_tracks_changes_and_resets_dismissal() {
        let mut running = false;
        let mut dismissed = false;

        assert!(!update_stitch_review_running_state(
            &mut running,
            &mut dismissed,
            false
        ));
        assert!(!running);
        assert!(!dismissed);

        assert!(update_stitch_review_running_state(
            &mut running,
            &mut dismissed,
            true
        ));
        assert!(running);
        assert!(!dismissed);

        dismissed = true;
        assert!(!update_stitch_review_running_state(
            &mut running,
            &mut dismissed,
            true
        ));
        assert!(running);
        assert!(dismissed);

        assert!(update_stitch_review_running_state(
            &mut running,
            &mut dismissed,
            false
        ));
        assert!(!running);
        assert!(!dismissed);
    }
}
