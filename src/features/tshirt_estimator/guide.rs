use gpui_kit::assets::IconName as LucideIcon;

use crate::ui::components::tool_guide::{
    GuideBadgeTone, GuideCalloutItem, ToolGuide, ToolGuideStep,
};

static STEPS: &[ToolGuideStep] = &[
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
            GuideCalloutItem::icon(
                LucideIcon::Search,
                "Read-Only Codebase Inspection",
                "Enter a Proposed Change Description and choose a Local Repository Path. Copilot inspects real files, modules, and architecture without modifying your repository.",
            ),
            GuideCalloutItem::icon(
                LucideIcon::GitMerge,
                "Optional Isolated Git Worktrees",
                "When Git Worktree Support is enabled in Settings, pick a Git Branch (defaults to develop) to analyze a clean temporary worktree that is removed automatically afterward.",
            ),
            GuideCalloutItem::icon(
                LucideIcon::SquareTerminal,
                "Live Exploration Console & Cancel",
                "Watch progress live, expand Details in the context bar to inspect inputs, or click Cancel anytime—cancelled runs clean up worktrees and preserve your form inputs.",
            ),
            GuideCalloutItem::icon(
                LucideIcon::Copy,
                "Structured Reasoning & Copy Result",
                "Review the Estimated Size badge, Reasoning & Complexity Analysis Markdown, and collapsible Agent Activity Log, then click Copy Result to share.",
            ),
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
            GuideCalloutItem::leading_badge(
                "XS",
                GuideBadgeTone::Green,
                "Extra Small • Usually < 1 day",
                "Tiny, isolated change such as a config tweak, typo fix, or single-line edit.",
            ),
            GuideCalloutItem::leading_badge(
                "S",
                GuideBadgeTone::Primary,
                "Small • Usually < 5 days",
                "Minor change such as a simple helper function, minor UI tweak, or focused unit test.",
            ),
            GuideCalloutItem::leading_badge(
                "M",
                GuideBadgeTone::Indigo,
                "Medium • Usually < 10 days",
                "Moderate change spanning a few files, such as a new feature slice, API endpoint, or schema change.",
            ),
            GuideCalloutItem::leading_badge(
                "L",
                GuideBadgeTone::Amber,
                "Large • Usually < 15 days",
                "Significant change involving a complex feature, module refactoring, or third-party integration.",
            ),
            GuideCalloutItem::leading_badge(
                "XL",
                GuideBadgeTone::Amber,
                "Extra Large • Usually > 15 days",
                "Very large effort such as a major architectural rewrite or database migration.",
            ),
        ],
        tip: Some(
            "Include constraints, target modules, or edge cases in your Proposed Change Description for sharper sizing—if a run fails or times out, use Retry or Edit Inputs. Reopen this guide anytime via the ? button in the header.",
        ),
    },
];

pub static GUIDE: ToolGuide = ToolGuide {
    title: "T-Shirt Estimator Guide",
    steps: STEPS,
};
