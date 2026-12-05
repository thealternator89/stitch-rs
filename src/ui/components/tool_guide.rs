use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, Size, Theme, WindowExt as _, h_flex,
    v_flex,
};
use gpui_kit::{
    AnyElement, App, Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div, hsla,
    prelude::FluentBuilder as _, px,
};

use crate::app_state::{ActiveView, AppState, GuideModalState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideBadgeTone {
    Muted,
    Primary,
    Indigo,
    Amber,
    Green,
}

impl GuideBadgeTone {
    fn color(self, theme: &Theme) -> Hsla {
        match self {
            Self::Muted => theme.muted_foreground,
            Self::Primary => theme.primary,
            Self::Indigo => hsla(243.0 / 360.0, 0.75, 0.59, 1.0),
            Self::Amber => hsla(38.0 / 360.0, 0.92, 0.50, 1.0),
            Self::Green => hsla(152.0 / 360.0, 0.76, 0.40, 1.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideBadgePlacement {
    LeadingFixed,
    Trailing,
}

#[derive(Debug, Clone, Copy)]
pub struct GuideCalloutItem {
    pub badge: Option<(&'static str, GuideBadgeTone)>,
    pub badge_placement: GuideBadgePlacement,
    pub icon: Option<LucideIcon>,
    pub title: &'static str,
    pub description: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct ToolGuideStep {
    pub nav_label: &'static str,
    pub title: &'static str,
    pub summary: &'static str,
    pub icon: LucideIcon,
    pub flow_stages: &'static [&'static str],
    pub items: &'static [GuideCalloutItem],
    pub tip: Option<&'static str>,
}

#[derive(Debug, Clone, Copy)]
pub struct ToolGuide {
    pub title: &'static str,
    pub steps: &'static [ToolGuideStep],
}

static SOLUTION_DESIGNER_STEPS: &[ToolGuideStep] = &[
    ToolGuideStep {
        nav_label: "Overview",
        title: "What Solution Designer Is",
        summary: "Solution Designer is a greenfield architecture and technical design workspace. Instead of inspecting an existing code repository, it guides you through structured interviews to produce cohesive Markdown design docs.",
        icon: LucideIcon::Layers,
        flow_stages: &[
            "1. Create Project",
            "2. Ground Rules",
            "3. Design Areas",
            "4. Refine & Finalize",
        ],
        items: &[
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::FolderOpen),
                title: "Lives on Disk as Plain Markdown",
                description: "Each project is a subfolder inside your Solution Design Directory containing README.md, one Markdown file per area, and a .stitch.json metadata file.",
            },
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::BookOpen),
                title: "Shared Context Across Documents",
                description: "Copilot reads README.md and sibling area docs during every session so decisions made in one area stay consistent across the whole system.",
            },
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Layers),
                title: "Built for Modular Specs",
                description: "Break large initiatives into focused Design Areas (e.g., Auth, Data Model, Ingestion) rather than one massive document.",
            },
        ],
        tip: Some(
            "You can click Open Folder anytime to inspect or edit files in your own editor, then click Reload to pull your changes back into Stitch.",
        ),
    },
    ToolGuideStep {
        nav_label: "Ground Rules",
        title: "Starting with Ground Rules",
        summary: "When you create a project, \"Start Ground Rules\" launches a short, upfront scoping interview to establish your project's foundation before diving into individual components.",
        icon: LucideIcon::Rocket,
        flow_stages: &[],
        items: &[
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::FileText),
                title: "Initial Working Context",
                description: "Brain-dump your goals, scale targets, constraints, non-goals, and rough architectural thoughts in the Create modal. More context means fewer basic questions.",
            },
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::MessagesSquare),
                title: "What the Interview Aligns On",
                description: "Copilot asks one focused question at a time to pin down system boundaries, key constraints, and how to split the solution into Design Areas.",
            },
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Folder),
                title: "What It Generates",
                description: "Completing Ground Rules writes Overview & Ground Rules (README.md) and creates stub .md files for each planned Design Area in the left sidebar.",
            },
        ],
        tip: Some(
            "Need to step away mid-scoping? Click Save & Pause to save your progress to README.md and resume later.",
        ),
    },
    ToolGuideStep {
        nav_label: "Design Areas",
        title: "Running Area Design Interviews",
        summary: "Once Ground Rules are ready, pick any Planned area in the sidebar (or click + New Area) to run a focused /grill-me interview that writes that area's high-level design doc.",
        icon: LucideIcon::MessagesSquare,
        flow_stages: &[],
        items: &[
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Sparkles),
                title: "Suggested Answer Chips",
                description: "Each question includes clickable quick answers with Copilot's recommended choice listed first. Click a chip or type your own answer.",
            },
            GuideCalloutItem {
                badge: Some(("Proceed", GuideBadgeTone::Primary)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::SkipForward),
                title: "Finish Early with Recommendations",
                description: "Want Copilot to wrap up now? Click Proceed to draft the full Markdown document using recommended defaults, logging unconfirmed choices under Risks & Open Questions.",
            },
            GuideCalloutItem {
                badge: Some(("Save & Pause", GuideBadgeTone::Amber)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Save),
                title: "Pause Without Guessing",
                description: "Writes only confirmed decisions plus a Remaining Interview Topics section to disk, marking the area Active so you can pick up later via Continue Interview.",
            },
            GuideCalloutItem {
                badge: Some(("End Session", GuideBadgeTone::Muted)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::X),
                title: "Discard In-Memory Q&A",
                description: "Closes the current interview transcript without writing unconfirmed changes (any Markdown already saved on disk is preserved).",
            },
        ],
        tip: Some(
            "Before starting a Planned area, you can paste extra requirements or constraints into the optional Additional Context box at the bottom.",
        ),
    },
    ToolGuideStep {
        nav_label: "Iterate & Statuses",
        title: "Editing, Refining & Statuses",
        summary: "Design documents stay live after the initial interview. Edit them directly, ask Copilot for targeted revisions, or track each area's maturity.",
        icon: LucideIcon::FileCheck,
        flow_stages: &[],
        items: &[
            GuideCalloutItem {
                badge: Some(("Planned", GuideBadgeTone::Muted)),
                badge_placement: GuideBadgePlacement::LeadingFixed,
                icon: None,
                title: "Stub Created",
                description: "Area is scaffolded from Ground Rules or added manually, ready for its initial design interview.",
            },
            GuideCalloutItem {
                badge: Some(("Active", GuideBadgeTone::Amber)),
                badge_placement: GuideBadgePlacement::LeadingFixed,
                icon: None,
                title: "Interview Paused",
                description: "Partial decisions are saved on disk. Click Continue Interview to resolve remaining topics, or Mark as Drafted when ready.",
            },
            GuideCalloutItem {
                badge: Some(("Drafted", GuideBadgeTone::Indigo)),
                badge_placement: GuideBadgePlacement::LeadingFixed,
                icon: None,
                title: "Full Draft Written",
                description: "Switch to Code view to edit Markdown directly (with autosave), click Refine for AI revisions, or Re-design (Q&A) for a fresh interview.",
            },
            GuideCalloutItem {
                badge: Some(("Finalized", GuideBadgeTone::Green)),
                badge_placement: GuideBadgePlacement::LeadingFixed,
                icon: None,
                title: "Signed Off",
                description: "Marks the area complete. You can click Reopen as Draft anytime if requirements evolve.",
            },
        ],
        tip: Some(
            "Pro tip: In Code view, highlight specific lines and click Attach Lines to Refine (or right-click) to scope Copilot's edits to just that section. Reopen this guide anytime via the ? button in the header.",
        ),
    },
];

static SOLUTION_DESIGNER_GUIDE: ToolGuide = ToolGuide {
    title: "Solution Designer Guide",
    steps: SOLUTION_DESIGNER_STEPS,
};

static DIAGRAM_BUILDER_STEPS: &[ToolGuideStep] = &[
    ToolGuideStep {
        nav_label: "Overview",
        title: "How Diagram Builder Works",
        summary: "Describe a system or flow in plain English—or point at a local codebase—and Diagram Builder renders a live Mermaid diagram you can iterate on and export.",
        icon: LucideIcon::Route,
        flow_stages: &["1. Describe", "2. Generate", "3. Iterate", "4. Export"],
        items: &[
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Sparkles),
                title: "One-Sided Generation",
                description: "Unlike Stitch's interview tools, Copilot skips back-and-forth Q&A and immediately drafts a complete Mermaid diagram (flowcharts, sequences, ER, state machines, C4, and more) using sensible defaults.",
            },
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::FolderOpen),
                title: "Optional Read-Only Codebase Grounding",
                description: "Attach a local project directory on the start screen so Copilot can inspect real modules, data models, and call chains without modifying any files.",
            },
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Check),
                title: "Local Validation & Auto-Fix",
                description: "Every diagram is parsed and rendered locally before display. If Mermaid syntax fails, Copilot automatically repairs it up to 3 times before surfacing a Retry Fix banner and broken source viewer.",
            },
        ],
        tip: Some(
            "Request follow-up edits anytime in the Changes panel on the right—Copilot always edits whichever diagram snapshot is currently active.",
        ),
    },
    ToolGuideStep {
        nav_label: "Workspace & Export",
        title: "Navigating, History & Exporting",
        summary: "Inspect the diagram or its Mermaid source, step through earlier versions, and export clean Light or Dark assets.",
        icon: LucideIcon::Save,
        flow_stages: &[],
        items: &[
            GuideCalloutItem {
                badge: Some(("Cmd/Ctrl+Z", GuideBadgeTone::Indigo)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Undo2),
                title: "Snapshot Undo & Redo",
                description: "Every valid render is saved in history. Use the toolbar buttons—or Cmd/Ctrl+Z and Cmd/Ctrl+Shift+Z outside the text box—to step through versions; sending a new change branches from the active snapshot.",
            },
            GuideCalloutItem {
                badge: Some(("Pan & Zoom", GuideBadgeTone::Primary)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Eye),
                title: "Diagram / Code & Canvas Controls",
                description: "Toggle between the rendered preview and Mermaid source. Drag the canvas to pan, scroll (or use − / +) to zoom from 20% to 400%, and click the zoom readout to reset to Fit.",
            },
            GuideCalloutItem {
                badge: Some(("Light / Dark", GuideBadgeTone::Amber)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Sun),
                title: "Independent Diagram Theme",
                description: "Toggle Light / Dark in the toolbar to re-render previews and exported SVG/PNG assets independently of Stitch's app theme.",
            },
            GuideCalloutItem {
                badge: Some(("MMD / SVG / PNG", GuideBadgeTone::Green)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Copy),
                title: "Copy or Save in 3 Formats",
                description: "Use Copy for Mermaid syntax or a PNG image on your clipboard, or Save to export .mmd, .svg, or .png files.",
            },
        ],
        tip: Some(
            "Click Cancel while Copilot is working to abort a turn and restore your draft prompt without losing the previous diagram. Reopen this guide anytime via the ? button in the header.",
        ),
    },
];

static DIAGRAM_BUILDER_GUIDE: ToolGuide = ToolGuide {
    title: "Diagram Builder Guide",
    steps: DIAGRAM_BUILDER_STEPS,
};

static TSHIRT_ESTIMATOR_STEPS: &[ToolGuideStep] = &[
    ToolGuideStep {
        nav_label: "Overview",
        title: "How T-Shirt Estimator Works",
        summary: "Describe a proposed feature, bug fix, or refactoring and point Stitch at a local codebase. Copilot inspects the repository read-only to produce an effort size (XS–XL) and complexity breakdown.",
        icon: LucideIcon::Shirt,
        flow_stages: &[
            "1. Describe Change",
            "2. Select Repo",
            "3. Explore",
            "4. Review & Copy",
        ],
        items: &[
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Search),
                title: "Read-Only Codebase Inspection",
                description: "Enter a Proposed Change Description and choose a Local Repository Path. Copilot inspects real files, modules, and architecture without modifying your repository.",
            },
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::GitMerge),
                title: "Optional Isolated Git Worktrees",
                description: "When Git Worktree Support is enabled in Settings, pick a Git Branch (defaults to develop) to analyze a clean temporary worktree that is removed automatically afterward.",
            },
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::SquareTerminal),
                title: "Live Exploration Console & Cancel",
                description: "Watch progress live, expand Details in the context bar to inspect inputs, or click Cancel anytime—cancelled runs clean up worktrees and preserve your form inputs.",
            },
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Copy),
                title: "Structured Reasoning & Copy Result",
                description: "Review the Estimated Size badge, Reasoning & Complexity Analysis Markdown, and collapsible Agent Activity Log, then click Copy Result to share.",
            },
        ],
        tip: Some(
            "Estimations keep running in the background if you switch tools, and Stitch sends a desktop notification when the estimate completes if the window is unfocused.",
        ),
    },
    ToolGuideStep {
        nav_label: "Sizing Scale",
        title: "Understanding the XS–XL Scale",
        summary: "Copilot assigns one of five effort sizes grounded in the files, risks, and verification work found in your codebase:",
        icon: LucideIcon::SlidersHorizontal,
        flow_stages: &[],
        items: &[
            GuideCalloutItem {
                badge: Some(("XS", GuideBadgeTone::Green)),
                badge_placement: GuideBadgePlacement::LeadingFixed,
                icon: None,
                title: "Extra Small • Usually < 1 day",
                description: "Tiny, isolated change such as a config tweak, typo fix, or single-line edit.",
            },
            GuideCalloutItem {
                badge: Some(("S", GuideBadgeTone::Primary)),
                badge_placement: GuideBadgePlacement::LeadingFixed,
                icon: None,
                title: "Small • Usually < 5 days",
                description: "Minor change such as a simple helper function, minor UI tweak, or focused unit test.",
            },
            GuideCalloutItem {
                badge: Some(("M", GuideBadgeTone::Indigo)),
                badge_placement: GuideBadgePlacement::LeadingFixed,
                icon: None,
                title: "Medium • Usually < 10 days",
                description: "Moderate change spanning a few files, such as a new feature slice, API endpoint, or schema change.",
            },
            GuideCalloutItem {
                badge: Some(("L", GuideBadgeTone::Amber)),
                badge_placement: GuideBadgePlacement::LeadingFixed,
                icon: None,
                title: "Large • Usually < 15 days",
                description: "Significant change involving a complex feature, module refactoring, or third-party integration.",
            },
            GuideCalloutItem {
                badge: Some(("XL", GuideBadgeTone::Amber)),
                badge_placement: GuideBadgePlacement::LeadingFixed,
                icon: None,
                title: "Extra Large • Usually > 15 days",
                description: "Very large effort such as a major architectural rewrite or database migration.",
            },
        ],
        tip: Some(
            "Include constraints, target modules, or edge cases in your Proposed Change Description for sharper sizing—if a run fails or times out, use Retry or Edit Inputs. Reopen this guide anytime via the ? button in the header.",
        ),
    },
];

static TSHIRT_ESTIMATOR_GUIDE: ToolGuide = ToolGuide {
    title: "T-Shirt Estimator Guide",
    steps: TSHIRT_ESTIMATOR_STEPS,
};

static CODE_EXPLAINER_STEPS: &[ToolGuideStep] = &[
    ToolGuideStep {
        nav_label: "Overview",
        title: "How Code Explainer Works",
        summary: "Point Code Explainer at a local repository and describe what you want to understand. Copilot inspects the codebase read-only to produce grounded technical documentation.",
        icon: LucideIcon::BookOpen,
        flow_stages: &[
            "1. Point to Repo",
            "2. Investigate",
            "3. Clarify",
            "4. Review & Export",
        ],
        items: &[
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Search),
                title: "Read-Only Codebase Investigation",
                description: "Choose a Project Directory and describe what should be explained. Copilot reads real files, call chains, and tests without modifying your repository.",
            },
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::GitMerge),
                title: "Optional Isolated Git Worktrees",
                description: "When Git Worktree Support is enabled in Settings, enter a Git Branch (Optional) to inspect that branch in an isolated worktree, or leave it blank for your working copy.",
            },
            GuideCalloutItem {
                badge: Some(("Proceed", GuideBadgeTone::Primary)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::MessagesSquare),
                title: "Clarifying Q&A When Needed",
                description: "If scope is ambiguous, Copilot asks focused questions with clickable suggestion chips. Reply with Enter, or click Proceed to write the documentation right away.",
            },
        ],
        tip: Some(
            "Mention specific entry points (files, functions, endpoints, or UI screens) and key terms in your request so Copilot zeroes in faster.",
        ),
    },
    ToolGuideStep {
        nav_label: "Docs & Export",
        title: "Reviewing, Refining & Exporting",
        summary: "Once the investigation finishes, review the generated Markdown document, request targeted revisions, or export it for your team.",
        icon: LucideIcon::FileText,
        flow_stages: &[],
        items: &[
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::BookOpen),
                title: "Grounded Technical Documentation",
                description: "Includes an Overview, Architecture & Components with Mermaid diagrams, Data Flow, Key Algorithms & Calculations, Data Models, Edge Cases, and Testing.",
            },
            GuideCalloutItem {
                badge: Some(("Refine", GuideBadgeTone::Primary)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Pencil),
                title: "Targeted Revisions",
                description: "Click Refine in the footer to expand a section, dig deeper into edge cases, or adjust the explanation without starting a new investigation.",
            },
            GuideCalloutItem {
                badge: Some(("Markdown", GuideBadgeTone::Green)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Save),
                title: "Copy or Save as Markdown",
                description: "Use Copy in the Investigation header to copy the raw Markdown, or click Save as Markdown in the footer to write a .md file to disk.",
            },
            GuideCalloutItem {
                badge: Some(("Cancel", GuideBadgeTone::Amber)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Square),
                title: "Cancel Active Turn or Reset",
                description: "Click Cancel while Copilot is working to abort a turn and restore your draft input, or use Details in the context bar to review your original prompt.",
            },
        ],
        tip: Some("Reopen this guide anytime via the ? button in the header."),
    },
];

static CODE_EXPLAINER_GUIDE: ToolGuide = ToolGuide {
    title: "Code Explainer Guide",
    steps: CODE_EXPLAINER_STEPS,
};

static PR_REVIEWER_STEPS: &[ToolGuideStep] = &[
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
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Plug),
                title: "Connect & Pick a PR",
                description: "Configure Azure DevOps or GitHub in Settings > Connectors, then pick a PR from Assigned to Me, Created by Me, All Active PRs, or Manual ID/URL.",
            },
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::GitMerge),
                title: "Automatic Repo Checkout & Cleanup",
                description: "Point to your local clone (remembered per repository). Stitch checks out the PR into an isolated temporary Git worktree when Git Worktree Support is enabled—or locally otherwise—and cleans up automatically.",
            },
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Layers),
                title: "Parallel Multi-Phase Execution",
                description: "Instead of one broad prompt, focused Markdown phases run in parallel against only the files matching each phase's glob filters, skipping irrelevant phases automatically.",
            },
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
            GuideCalloutItem {
                badge: Some(("~/.stitch/pr-reviewer", GuideBadgeTone::Primary)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::FolderOpen),
                title: "Markdown Phases & Templates",
                description: "Place .md phase files in phases/ (YAML frontmatter for title, group, include/exclude globs, model, attach, and template) and optional config.json for group ordering or criticInstruction. Use Open Phases Folder and Reload Phases in the header.",
            },
            GuideCalloutItem {
                badge: Some(("Groups & Critic", GuideBadgeTone::Indigo)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::List),
                title: "Toggle Phases & Critic",
                description: "Enable or disable entire phase groups, individual phases, and the Critic pass under Active Review Phases. Phases referencing an unavailable model are automatically unchecked.",
            },
            GuideCalloutItem {
                badge: Some(("Up to 5 Personas", GuideBadgeTone::Amber)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Users),
                title: "Personas, Model & Parallelism",
                description: "Define up to 5 personas in Settings > PR Reviewer to shape tone and focus—your chosen persona is remembered per PR author. Adjust Copilot Model, Review Agent Parallelism, and Specific Instructions per run.",
            },
            GuideCalloutItem {
                badge: Some(("description / story", GuideBadgeTone::Green)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::FileText),
                title: "Attach PR & Story Context",
                description: "Phases with attach: description or story pull in the PR description, linked work items or issues, and referenced docs so Copilot can verify requirements.",
            },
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
            GuideCalloutItem {
                badge: Some(("Approved", GuideBadgeTone::Green)),
                badge_placement: GuideBadgePlacement::LeadingFixed,
                icon: None,
                title: "Verified Draft Comment",
                description: "Confirmed in scope, accurate, and ready to review or post as-is.",
            },
            GuideCalloutItem {
                badge: Some(("Edited", GuideBadgeTone::Amber)),
                badge_placement: GuideBadgePlacement::LeadingFixed,
                icon: None,
                title: "Edited by Critic",
                description: "Refined for clarity, accuracy, or persona tone while keeping the core issue.",
            },
            GuideCalloutItem {
                badge: Some(("Merged", GuideBadgeTone::Primary)),
                badge_placement: GuideBadgePlacement::LeadingFixed,
                icon: None,
                title: "Merged by Critic",
                description: "Combines overlapping findings from multiple phases into a single comment.",
            },
            GuideCalloutItem {
                badge: Some(("Reply", GuideBadgeTone::Indigo)),
                badge_placement: GuideBadgePlacement::LeadingFixed,
                icon: None,
                title: "Reply to Existing Thread",
                description: "Suggests replying to an existing PR thread instead of opening a duplicate (reactivating resolved threads when an issue persists).",
            },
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
            GuideCalloutItem {
                badge: Some(("Changed Files", GuideBadgeTone::Primary)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Bot),
                title: "Live Progress & Diff Overview",
                description: "Monitor Prepare Repository, parallel phase statuses, and Critic progress. Expand Changed Files to inspect the PR diff or Details in the top bar for run settings.",
            },
            GuideCalloutItem {
                badge: Some(("Post / Reply", GuideBadgeTone::Green)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Send),
                title: "Publish Comments to the PR",
                description: "Click Post (or Reply on existing threads) to publish inline or general comments to Azure DevOps or GitHub. Posted cards collapse as Posted to PR.",
            },
            GuideCalloutItem {
                badge: Some(("Edit / Dismiss", GuideBadgeTone::Indigo)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::SquarePen),
                title: "Refine or Skip Drafts",
                description: "Click Edit on any card to tweak the Markdown body in a modal before posting, or click Dismiss to collapse comments you want to skip.",
            },
            GuideCalloutItem {
                badge: Some(("Cancel / Re-run", GuideBadgeTone::Amber)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::RotateCw),
                title: "Control & Recovery Actions",
                description: "Click Cancel while running to abort safely, Re-run or Edit Setup after finishing, or Clean Checkout if a recovery cleanup button appears.",
            },
        ],
        tip: Some(
            "If your local repo has uncommitted changes without worktrees enabled, Stitch alerts you before checkout so your work stays safe. Reopen this guide anytime via the ? button in the header.",
        ),
    },
];

static PR_REVIEWER_GUIDE: ToolGuide = ToolGuide {
    title: "PR Reviewer Guide",
    steps: PR_REVIEWER_STEPS,
};

static INCIDENT_WRITER_STEPS: &[ToolGuideStep] = &[
    ToolGuideStep {
        nav_label: "Overview",
        title: "How Incident Writer Works",
        summary: "Turn unstructured incident notes into a blameless Markdown incident report. Copilot runs a focused, one-question-at-a-time interview grounded strictly in what you share.",
        icon: LucideIcon::TriangleAlert,
        flow_stages: &["1. Paste Notes", "2. Interview", "3. Refine", "4. Export"],
        items: &[
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::FileText),
                title: "Start with Unstructured Notes",
                description: "Paste alerts, timeline notes, Slack threads, customer impact, or suspected cause into What do you know so far?, choose a Copilot Model, and click Start Interview.",
            },
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::MessagesSquare),
                title: "Purely Conversational & Fact-Grounded",
                description: "Copilot has no repository or shell access—it interviews you one question at a time and never fabricates unstated timestamps, metrics, owners, or root causes.",
            },
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::SlidersHorizontal),
                title: "Blameless Structure & Custom Prompts",
                description: "Drafts Executive Summary, Impact, Timeline, Root Cause, Resolution, and Action Items by default—or follows your custom instructions and template in Settings.",
            },
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Bot),
                title: "Context Bar & Cancel Controls",
                description: "Expand Details in the top bar anytime to review your initial incident notes, or click Cancel to abort an active session.",
            },
        ],
        tip: Some(
            "Your interview keeps running in the background if you switch tools, and Stitch sends a desktop notification when Copilot has a follow-up question while the window is unfocused.",
        ),
    },
    ToolGuideStep {
        nav_label: "Interview & Export",
        title: "Answering, Proceeding & Exporting",
        summary: "Answer questions with quick chips or custom replies, wrap up early whenever you have enough detail, and refine or export the final report.",
        icon: LucideIcon::FileCheck,
        flow_stages: &[],
        items: &[
            GuideCalloutItem {
                badge: Some(("I don't know / N/A", GuideBadgeTone::Indigo)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Sparkles),
                title: "Suggested Answers & Quick Responses",
                description: "Click a suggested answer chip or type your own reply (Enter to send). Use I don't know anytime to add [TBD] + Open Questions, or Not Applicable (on optional questions) to exclude the topic entirely.",
            },
            GuideCalloutItem {
                badge: Some(("Proceed", GuideBadgeTone::Primary)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::SkipForward),
                title: "Draft Early Anytime",
                description: "Click Proceed (or type proceed) to stop questioning immediately and generate the report from confirmed facts, marking any remaining gaps with [TBD] under Open Questions.",
            },
            GuideCalloutItem {
                badge: Some(("Refine", GuideBadgeTone::Amber)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Pencil),
                title: "Targeted Post-Draft Revisions",
                description: "Once the report is ready, click Refine to request changes or expansions; Copilot only asks clarifying questions if your instructions are ambiguous.",
            },
            GuideCalloutItem {
                badge: Some(("Copy / Save", GuideBadgeTone::Green)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Save),
                title: "Copy or Save as Markdown",
                description: "Click Copy in the pane header to copy the Markdown report to your clipboard, or Save as Markdown in the footer to export a .md file.",
            },
        ],
        tip: Some(
            "Required questions show a Required badge and hide Not Applicable, while I don't know remains available. Reopen this guide anytime via the ? button in the header.",
        ),
    },
];

static INCIDENT_WRITER_GUIDE: ToolGuide = ToolGuide {
    title: "Incident Writer Guide",
    steps: INCIDENT_WRITER_STEPS,
};

static STORY_WRITER_STEPS: &[ToolGuideStep] = &[
    ToolGuideStep {
        nav_label: "Overview",
        title: "How Story Writer Works",
        summary: "Story Writer combines a Confluence specification page and a parent feature ticket to stream structured user stories with descriptions, acceptance criteria, and notes.",
        icon: LucideIcon::FileText,
        flow_stages: &[
            "1. Pick Sources",
            "2. Generate",
            "3. Review & Edit",
            "4. Create Stories",
        ],
        items: &[
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Search),
                title: "Confluence Page & Parent Feature",
                description: "Search Page Search (Confluence) by title or numeric ID and pick a parent item in Feature ID / Search. Click Fetch on either field to preview its contents first.",
            },
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Sparkles),
                title: "Optional Context & Live Streaming",
                description: "Use Additional Context (Optional) to guide scope or how stories should be split, then click Generate Stories. Cards stream into Generated Stories as Copilot produces them.",
            },
            GuideCalloutItem {
                badge: Some(("Cancel", GuideBadgeTone::Amber)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::X),
                title: "Stop Generation Anytime",
                description: "Click Cancel in the context bar while Copilot is running to abort the active generation without losing cards already streamed.",
            },
        ],
        tip: Some(
            "Expand Details in the context bar to inspect the fetched Confluence page, parent feature, and prompt context while reviewing stories.",
        ),
    },
    ToolGuideStep {
        nav_label: "Review & Create",
        title: "Editing, Discarding & Creating Stories",
        summary: "Review each generated story card, refine its details inline, and publish approved stories directly under the parent feature.",
        icon: LucideIcon::Layers,
        flow_stages: &[],
        items: &[
            GuideCalloutItem {
                badge: Some(("Edit", GuideBadgeTone::Primary)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Pencil),
                title: "Inline Card Editor",
                description: "Click Edit on any uncreated card to update its Title, Description, Acceptance Criteria, or Notes, then click Save Changes (marks the card Edited).",
            },
            GuideCalloutItem {
                badge: Some(("Discard", GuideBadgeTone::Muted)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Trash),
                title: "Skip Unwanted Stories",
                description: "Click Discard to mark a card Discarded and collapse it, or use Collapse / Expand to keep long story lists tidy.",
            },
            GuideCalloutItem {
                badge: Some(("Create Story", GuideBadgeTone::Green)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Plus),
                title: "Publish Under Parent Feature",
                description: "Click Create Story on a card to create the ticket in Azure DevOps or GitHub linked to your parent feature, updating the card badge to Created #<id>.",
            },
        ],
        tip: Some(
            "If a connector is missing, click Connectors in the header to configure Atlassian Confluence and Azure DevOps or GitHub. Reopen this guide anytime via the ? button in the header.",
        ),
    },
];

static STORY_WRITER_GUIDE: ToolGuide = ToolGuide {
    title: "Story Writer Guide",
    steps: STORY_WRITER_STEPS,
};

static TEST_CASE_WRITER_STEPS: &[ToolGuideStep] = &[
    ToolGuideStep {
        nav_label: "Overview",
        title: "How Test Case Writer Works",
        summary: "Test Case Writer reads a ticket from your issue tracker and streams structured test scenarios—with preconditions, steps, and expected results—into an editable table.",
        icon: LucideIcon::ClipboardCheck,
        flow_stages: &[
            "1. Select Ticket",
            "2. Generate",
            "3. Edit & Reorder",
            "4. Publish",
        ],
        items: &[
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Search),
                title: "Search & Preview Your Ticket",
                description: "Find a ticket by title, text, or ID in Ticket Search, and optionally click Fetch to preview its description before generating.",
            },
            GuideCalloutItem {
                badge: None,
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Sparkles),
                title: "Additional Context & Streaming Table",
                description: "Add focus areas such as edge cases or accessibility in Additional Context (Optional), then click Generate Test Cases to stream TC-1, TC-2, … rows live.",
            },
            GuideCalloutItem {
                badge: Some(("Cancel", GuideBadgeTone::Amber)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::X),
                title: "Abort an Active Run",
                description: "Click Cancel in the context bar while Copilot is streaming to stop generation and keep any rows already parsed.",
            },
        ],
        tip: Some(
            "Expand Details in the context bar anytime to inspect the fetched ticket and prompt context.",
        ),
    },
    ToolGuideStep {
        nav_label: "Table & Publish",
        title: "Reordering, Editing & Publishing",
        summary: "Organize your test suite in the table, copy it as Markdown, or publish it straight back to the ticket.",
        icon: LucideIcon::ListTodo,
        flow_stages: &[],
        items: &[
            GuideCalloutItem {
                badge: Some(("Alt+↑ / ↓", GuideBadgeTone::Indigo)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::ArrowUpDown),
                title: "Select & Reorder Rows",
                description: "Click a row (or press ↑ / ↓) to select it, then drag the grip handle, click ↑ / ↓, or press Alt+↑ / Alt+↓ to reorder. TC-* IDs renumber automatically.",
            },
            GuideCalloutItem {
                badge: Some(("Undo", GuideBadgeTone::Amber)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Trash),
                title: "Soft-Delete & Restore",
                description: "Delete unwanted rows without losing them immediately—click Undo on any deleted row to restore it to the active table.",
            },
            GuideCalloutItem {
                badge: Some(("Copy Table", GuideBadgeTone::Primary)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::Copy),
                title: "Copy as Markdown Table",
                description: "Click Copy Table in the toolbar to copy all active test cases as a formatted Markdown table to your clipboard.",
            },
            GuideCalloutItem {
                badge: Some(("Comment / Task", GuideBadgeTone::Green)),
                badge_placement: GuideBadgePlacement::Trailing,
                icon: Some(LucideIcon::MessageSquare),
                title: "Publish Back to Ticket",
                description: "Use Add as Comment to post the test table on the ticket, or Add as Testing Task to create a linked testing task.",
            },
        ],
        tip: Some(
            "If your issue tracker is not configured yet, click Connectors in the header to open Settings. Reopen this guide anytime via the ? button in the header.",
        ),
    },
];

static TEST_CASE_WRITER_GUIDE: ToolGuide = ToolGuide {
    title: "Test Case Writer Guide",
    steps: TEST_CASE_WRITER_STEPS,
};

pub fn tool_guide_for(view: ActiveView) -> Option<&'static ToolGuide> {
    match view {
        ActiveView::TShirtEstimator => Some(&TSHIRT_ESTIMATOR_GUIDE),
        ActiveView::SolutionDesigner => Some(&SOLUTION_DESIGNER_GUIDE),
        ActiveView::DiagramBuilder => Some(&DIAGRAM_BUILDER_GUIDE),
        ActiveView::CodeExplainer => Some(&CODE_EXPLAINER_GUIDE),
        ActiveView::PrReviewer => Some(&PR_REVIEWER_GUIDE),
        ActiveView::IncidentReportAssistant => Some(&INCIDENT_WRITER_GUIDE),
        ActiveView::StoryWriter => Some(&STORY_WRITER_GUIDE),
        ActiveView::TestCaseWriter => Some(&TEST_CASE_WRITER_GUIDE),
        _ => None,
    }
}

pub fn has_tool_guide(view: ActiveView) -> bool {
    tool_guide_for(view).is_some()
}

pub fn render_tool_guide_button(
    id: &'static str,
    view: ActiveView,
    app_state: Entity<AppState>,
) -> Option<AnyElement> {
    if !has_tool_guide(view) {
        return None;
    }

    Some(
        div()
            .id((id, 0usize))
            .flex_shrink_0()
            .tooltip(|window, cx| Tooltip::new("Tool Guide").build(window, cx))
            .child(
                Button::new(id)
                    .ghost()
                    .small()
                    .icon(Icon::new(LucideIcon::CircleQuestionMark).small())
                    .on_click(move |_, window, cx| {
                        open_tool_guide_modal(view, app_state.clone(), window, cx);
                    }),
            )
            .into_any_element(),
    )
}

pub fn open_tool_guide_modal(
    view: ActiveView,
    app_state: Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(guide) = tool_guide_for(view) else {
        return;
    };
    if app_state.read(cx).guide_modal_state.is_some() {
        return;
    }

    app_state.update(cx, |state, cx| {
        state.guide_modal_state = Some(GuideModalState { view, step: 0 });
        state.mark_tool_guide_seen(view);
        cx.notify();
    });

    window.open_dialog(cx, move |dialog, _window, cx| {
        let total_steps = guide.steps.len();
        let current_step_idx = app_state
            .read(cx)
            .guide_modal_state
            .filter(|s| s.view == view)
            .map(|s| s.step.min(total_steps.saturating_sub(1)))
            .unwrap_or(0);
        let step = &guide.steps[current_step_idx];
        let is_multi_step = total_steps > 1;
        let is_first = current_step_idx == 0;
        let is_last = current_step_idx + 1 >= total_steps;

        let theme = cx.theme();
        let app_state_for_close = app_state.clone();
        let app_state_for_next = app_state.clone();
        let app_state_for_done = app_state.clone();

        let step_tabs =
            h_flex()
                .w_full()
                .gap_1p5()
                .flex_wrap()
                .children(guide.steps.iter().enumerate().map(|(idx, s)| {
                    let is_active = idx == current_step_idx;
                    let app_state_for_tab = app_state.clone();
                    h_flex()
                        .id(("tool-guide-tab", idx))
                        .items_center()
                        .gap_1p5()
                        .px_2p5()
                        .py_1()
                        .rounded(theme.radius)
                        .border_1()
                        .border_color(if is_active {
                            theme.primary.opacity(0.45)
                        } else {
                            theme.border
                        })
                        .bg(if is_active {
                            theme.primary.opacity(0.12)
                        } else {
                            theme.sidebar
                        })
                        .text_xs()
                        .font_weight(if is_active {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(if is_active {
                            theme.primary
                        } else {
                            theme.muted_foreground
                        })
                        .cursor_pointer()
                        .hover(|st| st.bg(theme.secondary_hover))
                        .on_click(move |_, _, cx| {
                            app_state_for_tab.update(cx, |state, cx| {
                                state.guide_modal_state = Some(GuideModalState { view, step: idx });
                                cx.notify();
                            });
                        })
                        .child(format!("{}. {}", idx + 1, s.nav_label))
                }));

        let flow_strip = (!step.flow_stages.is_empty()).then(|| {
            let mut row = h_flex()
                .w_full()
                .items_center()
                .flex_wrap()
                .gap_1p5()
                .p_2p5()
                .rounded(theme.radius)
                .border_1()
                .border_color(theme.border)
                .bg(theme.background);

            for (idx, stage) in step.flow_stages.iter().enumerate() {
                if idx > 0 {
                    row = row.child(
                        Icon::new(LucideIcon::ArrowRight)
                            .xsmall()
                            .text_color(theme.muted_foreground),
                    );
                }
                row = row.child(
                    div()
                        .px_2()
                        .py_0p5()
                        .rounded(theme.radius)
                        .bg(theme.secondary)
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.foreground)
                        .child(*stage),
                );
            }
            row
        });

        let render_badge = |label: &'static str, tone: GuideBadgeTone, fixed_width: bool| {
            let col = tone.color(theme);
            let pill = div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .px_2()
                .py_0p5()
                .rounded(px(4.))
                .border_1()
                .border_color(col.opacity(0.4))
                .bg(col.opacity(0.12))
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(col)
                .child(label);
            if fixed_width {
                pill.w(px(78.)).into_any_element()
            } else {
                pill.into_any_element()
            }
        };

        let item_rows = step.items.iter().map(|item| {
            let leading: AnyElement = if item.badge_placement == GuideBadgePlacement::LeadingFixed
                && let Some((label, tone)) = item.badge
            {
                render_badge(label, tone, true)
            } else if let Some(icon) = item.icon {
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .size(px(24.))
                    .rounded(theme.radius)
                    .bg(theme.secondary)
                    .text_color(theme.primary)
                    .child(Icon::new(icon).small())
                    .into_any_element()
            } else {
                div().size(px(8.)).into_any_element()
            };

            let trailing_badge = (item.badge_placement == GuideBadgePlacement::Trailing)
                .then_some(item.badge)
                .flatten()
                .map(|(label, tone)| render_badge(label, tone, false));

            h_flex()
                .w_full()
                .items_start()
                .gap_3()
                .p_2p5()
                .rounded(theme.radius)
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .child(leading)
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.foreground)
                                        .child(item.title),
                                )
                                .when_some(trailing_badge, |row, badge| row.child(badge)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(item.description),
                        ),
                )
        });

        let step_card = v_flex()
            .w_full()
            .p_4()
            .gap_3()
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .child(
                h_flex()
                    .items_center()
                    .gap_2p5()
                    .child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .justify_center()
                            .size(px(28.))
                            .rounded(theme.radius)
                            .bg(theme.primary.opacity(0.12))
                            .text_color(theme.primary)
                            .child(Icon::new(step.icon).small()),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(step.title),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(step.summary),
            )
            .when_some(flow_strip, |card, strip| card.child(strip))
            .child(v_flex().gap_2().children(item_rows))
            .when_some(step.tip, |card, tip| {
                card.child(
                    h_flex()
                        .items_start()
                        .gap_2()
                        .p_2p5()
                        .rounded(theme.radius)
                        .border_1()
                        .border_color(theme.primary.opacity(0.35))
                        .bg(theme.primary.opacity(0.08))
                        .child(
                            Icon::new(LucideIcon::Info)
                                .small()
                                .text_color(theme.primary)
                                .flex_shrink_0(),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .text_color(theme.foreground)
                                .child(tip),
                        ),
                )
            });

        let body = v_flex()
            .w_full()
            .gap_3()
            .when(is_multi_step, |col| col.child(step_tabs))
            .child(step_card);

        let dots = h_flex()
            .items_center()
            .gap_1p5()
            .children((0..total_steps).map(|idx| {
                let is_active = idx == current_step_idx;
                let app_state_for_dot = app_state.clone();
                div()
                    .id(("tool-guide-dot", idx))
                    .h(px(6.))
                    .w(if is_active { px(18.) } else { px(6.) })
                    .rounded_full()
                    .bg(if is_active {
                        theme.primary
                    } else {
                        theme.muted_foreground.opacity(0.35)
                    })
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        app_state_for_dot.update(cx, |state, cx| {
                            state.guide_modal_state = Some(GuideModalState { view, step: idx });
                            cx.notify();
                        });
                    })
            }));

        let primary_btn = if is_last {
            Button::new("tool-guide-done")
                .primary()
                .icon(Icon::new(LucideIcon::Check).small())
                .label("Done")
                .on_click(move |_, window, cx| {
                    app_state_for_done.update(cx, |state, cx| {
                        state.guide_modal_state = None;
                        state.mark_tool_guide_seen(view);
                        cx.notify();
                    });
                    window.close_dialog(cx);
                })
        } else {
            Button::new("tool-guide-next")
                .primary()
                .icon(Icon::new(LucideIcon::ArrowRight).small())
                .label("Next")
                .on_click(move |_, _, cx| {
                    app_state_for_next.update(cx, |state, cx| {
                        let next_step = (current_step_idx + 1).min(total_steps.saturating_sub(1));
                        state.guide_modal_state = Some(GuideModalState {
                            view,
                            step: next_step,
                        });
                        cx.notify();
                    });
                })
        };

        dialog
            .w(px(660.))
            .overlay_closable(true)
            .close_button(true)
            .on_close(move |_, _, cx| {
                app_state_for_close.update(cx, |state, cx| {
                    state.guide_modal_state = None;
                    state.mark_tool_guide_seen(view);
                    cx.notify();
                });
            })
            .title(
                h_flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .pr_6()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Icon::new(view.icon())
                                    .with_size(Size::Medium)
                                    .text_color(theme.primary),
                            )
                            .child(guide.title),
                    )
                    .when(is_multi_step, |row| {
                        row.child(
                            div()
                                .px_2()
                                .py_0p5()
                                .rounded(theme.radius)
                                .bg(theme.secondary)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.muted_foreground)
                                .child(format!("{} / {}", current_step_idx + 1, total_steps)),
                        )
                    }),
            )
            .child(body)
            .footer(
                h_flex()
                    .w_full()
                    .items_center()
                    .when(is_multi_step, |row| row.justify_between().child(dots))
                    .when(!is_multi_step, |row| row.justify_end())
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .when(is_multi_step, |row| {
                                let app_state_for_back = app_state.clone();
                                row.child(
                                    Button::new("tool-guide-back")
                                        .ghost()
                                        .disabled(is_first)
                                        .icon(Icon::new(LucideIcon::ArrowLeft).small())
                                        .label("Back")
                                        .on_click(move |_, _, cx| {
                                            app_state_for_back.update(cx, |state, cx| {
                                                let prev_step = current_step_idx.saturating_sub(1);
                                                state.guide_modal_state = Some(GuideModalState {
                                                    view,
                                                    step: prev_step,
                                                });
                                                cx.notify();
                                            });
                                        }),
                                )
                            })
                            .child(primary_btn),
                    ),
            )
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solution_designer_guide_has_four_non_empty_steps() {
        assert!(has_tool_guide(ActiveView::SolutionDesigner));
        let guide = tool_guide_for(ActiveView::SolutionDesigner).expect("solution designer guide");
        assert!(!guide.title.trim().is_empty());
        assert_eq!(guide.steps.len(), 4);

        for step in guide.steps {
            assert!(!step.nav_label.trim().is_empty());
            assert!(!step.title.trim().is_empty());
            assert!(!step.summary.trim().is_empty());
            assert!(!step.items.is_empty());
            for item in step.items {
                assert!(!item.title.trim().is_empty());
                assert!(!item.description.trim().is_empty());
            }
        }
    }

    #[test]
    fn diagram_builder_guide_has_two_non_empty_steps() {
        assert!(has_tool_guide(ActiveView::DiagramBuilder));
        let guide = tool_guide_for(ActiveView::DiagramBuilder).expect("diagram builder guide");
        assert!(!guide.title.trim().is_empty());
        assert_eq!(guide.steps.len(), 2);
        assert!(!guide.steps[0].flow_stages.is_empty());

        for step in guide.steps {
            assert!(!step.nav_label.trim().is_empty());
            assert!(!step.title.trim().is_empty());
            assert!(!step.summary.trim().is_empty());
            assert!(!step.items.is_empty());
            for item in step.items {
                assert!(!item.title.trim().is_empty());
                assert!(!item.description.trim().is_empty());
            }
        }
    }

    #[test]
    fn tshirt_estimator_guide_has_two_non_empty_steps() {
        assert!(has_tool_guide(ActiveView::TShirtEstimator));
        let guide = tool_guide_for(ActiveView::TShirtEstimator).expect("tshirt estimator guide");
        assert!(!guide.title.trim().is_empty());
        assert_eq!(guide.steps.len(), 2);
        assert!(!guide.steps[0].flow_stages.is_empty());

        for step in guide.steps {
            assert!(!step.nav_label.trim().is_empty());
            assert!(!step.title.trim().is_empty());
            assert!(!step.summary.trim().is_empty());
            assert!(!step.items.is_empty());
            for item in step.items {
                assert!(!item.title.trim().is_empty());
                assert!(!item.description.trim().is_empty());
            }
        }
    }

    #[test]
    fn code_explainer_guide_has_two_non_empty_steps() {
        assert!(has_tool_guide(ActiveView::CodeExplainer));
        let guide = tool_guide_for(ActiveView::CodeExplainer).expect("code explainer guide");
        assert!(!guide.title.trim().is_empty());
        assert_eq!(guide.steps.len(), 2);
        assert!(!guide.steps[0].flow_stages.is_empty());

        for step in guide.steps {
            assert!(!step.nav_label.trim().is_empty());
            assert!(!step.title.trim().is_empty());
            assert!(!step.summary.trim().is_empty());
            assert!(!step.items.is_empty());
            for item in step.items {
                assert!(!item.title.trim().is_empty());
                assert!(!item.description.trim().is_empty());
            }
        }
    }

    #[test]
    fn pr_reviewer_guide_has_four_non_empty_steps() {
        assert!(has_tool_guide(ActiveView::PrReviewer));
        let guide = tool_guide_for(ActiveView::PrReviewer).expect("pr reviewer guide");
        assert!(!guide.title.trim().is_empty());
        assert_eq!(guide.steps.len(), 4);
        assert!(!guide.steps[0].flow_stages.is_empty());

        for step in guide.steps {
            assert!(!step.nav_label.trim().is_empty());
            assert!(!step.title.trim().is_empty());
            assert!(!step.summary.trim().is_empty());
            assert!(!step.items.is_empty());
            for item in step.items {
                assert!(!item.title.trim().is_empty());
                assert!(!item.description.trim().is_empty());
            }
        }
    }

    #[test]
    fn incident_writer_guide_has_two_non_empty_steps() {
        assert!(has_tool_guide(ActiveView::IncidentReportAssistant));
        let guide =
            tool_guide_for(ActiveView::IncidentReportAssistant).expect("incident writer guide");
        assert!(!guide.title.trim().is_empty());
        assert_eq!(guide.steps.len(), 2);
        assert!(!guide.steps[0].flow_stages.is_empty());

        for step in guide.steps {
            assert!(!step.nav_label.trim().is_empty());
            assert!(!step.title.trim().is_empty());
            assert!(!step.summary.trim().is_empty());
            assert!(!step.items.is_empty());
            for item in step.items {
                assert!(!item.title.trim().is_empty());
                assert!(!item.description.trim().is_empty());
            }
        }
    }

    #[test]
    fn story_writer_guide_has_two_non_empty_steps() {
        assert!(has_tool_guide(ActiveView::StoryWriter));
        let guide = tool_guide_for(ActiveView::StoryWriter).expect("story writer guide");
        assert!(!guide.title.trim().is_empty());
        assert_eq!(guide.steps.len(), 2);
        assert!(!guide.steps[0].flow_stages.is_empty());

        for step in guide.steps {
            assert!(!step.nav_label.trim().is_empty());
            assert!(!step.title.trim().is_empty());
            assert!(!step.summary.trim().is_empty());
            assert!(!step.items.is_empty());
            for item in step.items {
                assert!(!item.title.trim().is_empty());
                assert!(!item.description.trim().is_empty());
            }
        }
    }

    #[test]
    fn test_case_writer_guide_has_two_non_empty_steps() {
        assert!(has_tool_guide(ActiveView::TestCaseWriter));
        let guide = tool_guide_for(ActiveView::TestCaseWriter).expect("test case writer guide");
        assert!(!guide.title.trim().is_empty());
        assert_eq!(guide.steps.len(), 2);
        assert!(!guide.steps[0].flow_stages.is_empty());

        for step in guide.steps {
            assert!(!step.nav_label.trim().is_empty());
            assert!(!step.title.trim().is_empty());
            assert!(!step.summary.trim().is_empty());
            assert!(!step.items.is_empty());
            for item in step.items {
                assert!(!item.title.trim().is_empty());
                assert!(!item.description.trim().is_empty());
            }
        }
    }

    #[test]
    fn other_views_return_none_until_authored() {
        assert!(!has_tool_guide(ActiveView::Settings));
        assert!(tool_guide_for(ActiveView::Settings).is_none());
    }
}
