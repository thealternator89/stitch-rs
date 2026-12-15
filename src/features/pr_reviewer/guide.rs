use gpui_kit::assets::IconName as LucideIcon;

use crate::ui::components::tool_guide::{
    GuideBadgeTone, GuideCalloutItem, ToolGuide, ToolGuideStep,
};

static STEPS: &[ToolGuideStep] = &[
    ToolGuideStep {
        nav_label: "Overview",
        title: "How PR Reviewer Works",
        summary: "PR Reviewer runs targeted, multi-phase local code reviews against Azure DevOps or GitHub pull requests, followed by an optional AI Critic pass before you post any comments.",
        icon: LucideIcon::GitPullRequest,
        flow_stages: &[
            "1. Select PR",
            "2. Configure",
            "3. Run Phases",
            "4. Critic & Post",
        ],
        items: &[
            GuideCalloutItem::icon(
                LucideIcon::Plug,
                "Connect & Pick a PR",
                "Configure Azure DevOps or GitHub in Settings > Connectors, then pick a PR from Assigned to Me, Created by Me, All Active PRs, or Manual ID/URL.",
            ),
            GuideCalloutItem::icon(
                LucideIcon::GitMerge,
                "Automatic Repo Checkout & Cleanup",
                "Point to your local clone (remembered per repository). Stitch checks out the PR into an isolated temporary Git worktree when Git Worktree Support is enabled—or locally otherwise—and cleans up automatically.",
            ),
            GuideCalloutItem::icon(
                LucideIcon::Layers,
                "Parallel Multi-Phase Execution",
                "Instead of one broad prompt, focused Markdown phases run in parallel against only the files matching each phase's glob filters, skipping irrelevant phases automatically.",
            ),
        ],
        tip: Some(
            "Reviews keep running in the background if you switch tools, and Stitch sends a desktop notification when finished if the window is unfocused.",
        ),
    },
    ToolGuideStep {
        nav_label: "Phases & Setup",
        title: "Customizing Phases, Personas & Options",
        summary: "Review rules live locally on disk so every engineer can tailor checks, models, and tone to their workflow.",
        icon: LucideIcon::SlidersHorizontal,
        flow_stages: &[],
        items: &[
            GuideCalloutItem::with_badge(
                LucideIcon::FolderOpen,
                "~/.stitch/pr-reviewer",
                GuideBadgeTone::Primary,
                "Markdown Phases & Templates",
                "Place .md phase files in phases/ (excluding files starting with _ or .; YAML frontmatter for title, group, include/exclude globs, model, attach, and template), optional plain Markdown Critic instructions in phases/_critic.md (frontmatter ignored), and optional config.json for group ordering or fallback criticInstruction. Use Open Phases Folder and Reload Phases in the header.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::List,
                "Groups & Critic",
                GuideBadgeTone::Indigo,
                "Toggle Phases & Critic",
                "Enable or disable entire phase groups, individual phases, and the Critic pass under Active Review Phases. Phases referencing an unavailable model are automatically unchecked.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::Users,
                "Up to 5 Personas",
                GuideBadgeTone::Amber,
                "Personas, Model & Parallelism",
                "Define up to 5 personas in Settings > PR Reviewer to shape tone and focus—your chosen persona is remembered per PR author. Adjust Copilot Model, Review Agent Parallelism, and Specific Instructions per run.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::FileText,
                "description / story",
                GuideBadgeTone::Green,
                "Attach PR & Story Context",
                "Phases with attach: description or story pull in the PR description, linked work items or issues, and referenced docs so Copilot can verify requirements.",
            ),
        ],
        tip: Some(
            "Keep each phase narrow and focused on one concern—Stitch tells Copilot to ignore out-of-scope issues to reduce duplicate or noisy comments.",
        ),
    },
    ToolGuideStep {
        nav_label: "AI Critic",
        title: "Understanding the AI Critic Pass",
        summary: "When Critic is enabled, a lead-reviewer pass runs after all phases finish to validate, deduplicate, and check existing PR threads before presenting comments.",
        icon: LucideIcon::UserCheck,
        flow_stages: &[],
        items: &[
            GuideCalloutItem::leading_badge(
                "Approved",
                GuideBadgeTone::Green,
                "Verified Draft Comment",
                "Confirmed in scope, accurate, and ready to review or post as-is.",
            ),
            GuideCalloutItem::leading_badge(
                "Edited",
                GuideBadgeTone::Amber,
                "Edited by Critic",
                "Refined for clarity, accuracy, or persona tone while keeping the core issue.",
            ),
            GuideCalloutItem::leading_badge(
                "Merged",
                GuideBadgeTone::Primary,
                "Merged by Critic",
                "Combines overlapping findings from multiple phases into a single comment.",
            ),
            GuideCalloutItem::leading_badge(
                "Reply",
                GuideBadgeTone::Indigo,
                "Reply to Existing Thread",
                "Suggests replying to an existing PR thread instead of opening a duplicate (reactivating resolved threads when an issue persists).",
            ),
        ],
        tip: Some(
            "Dropped findings appear under Rejected Comments (expandable with the Critic's reason). Switch between Critiqued and Unvalidated in the Review Comments header anytime.",
        ),
    },
    ToolGuideStep {
        nav_label: "Review & Post",
        title: "Inspecting Progress & Posting Comments",
        summary: "Nothing is posted automatically. Track live phase progress on the left, inspect each comment with its code context on the right, and choose what to publish.",
        icon: LucideIcon::Send,
        flow_stages: &[],
        items: &[
            GuideCalloutItem::with_badge(
                LucideIcon::Bot,
                "Changed Files",
                GuideBadgeTone::Primary,
                "Live Progress & Diff Overview",
                "Monitor Prepare Repository, parallel phase statuses, and Critic progress. Expand Changed Files to inspect the PR diff or Details in the top bar for run settings.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::Send,
                "Post / Reply",
                GuideBadgeTone::Green,
                "Publish Comments to the PR",
                "Click Post (or Reply on existing threads) to publish inline or general comments to Azure DevOps or GitHub. Posted cards collapse as Posted to PR.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::SquarePen,
                "Edit / Dismiss",
                GuideBadgeTone::Indigo,
                "Refine or Skip Drafts",
                "Click Edit on any card to tweak the Markdown body in a modal before posting, or click Dismiss to collapse comments you want to skip.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::RotateCw,
                "Cancel / Re-run",
                GuideBadgeTone::Amber,
                "Control & Recovery Actions",
                "Click Cancel while running to abort safely, Re-run or Edit Setup after finishing, or Clean Checkout if a recovery cleanup button appears.",
            ),
        ],
        tip: Some(
            "If your local repo has uncommitted changes without worktrees enabled, Stitch alerts you before checkout so your work stays safe. Reopen this guide anytime via the ? button in the header.",
        ),
    },
];

pub static GUIDE: ToolGuide = ToolGuide {
    title: "PR Reviewer Guide",
    steps: STEPS,
};
