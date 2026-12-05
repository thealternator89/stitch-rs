use gpui_kit::assets::IconName as LucideIcon;

use crate::ui::components::tool_guide::{
    GuideBadgeTone, GuideCalloutItem, ToolGuide, ToolGuideStep,
};

static STEPS: &[ToolGuideStep] = &[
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
            GuideCalloutItem::icon(
                LucideIcon::Search,
                "Read-Only Codebase Investigation",
                "Choose a Project Directory and describe what should be explained. Copilot reads real files, call chains, and tests without modifying your repository.",
            ),
            GuideCalloutItem::icon(
                LucideIcon::GitMerge,
                "Optional Isolated Git Worktrees",
                "When Git Worktree Support is enabled in Settings, enter a Git Branch (Optional) to inspect that branch in an isolated worktree, or leave it blank for your working copy.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::MessagesSquare,
                "Proceed",
                GuideBadgeTone::Primary,
                "Clarifying Q&A When Needed",
                "If scope is ambiguous, Copilot asks focused questions with clickable suggestion chips. Reply with Enter, or click Proceed to write the documentation right away.",
            ),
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
            GuideCalloutItem::icon(
                LucideIcon::BookOpen,
                "Grounded Technical Documentation",
                "Includes an Overview, Architecture & Components with Mermaid diagrams, Data Flow, Key Algorithms & Calculations, Data Models, Edge Cases, and Testing.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::Pencil,
                "Refine",
                GuideBadgeTone::Primary,
                "Targeted Revisions",
                "Click Refine in the footer to expand a section, dig deeper into edge cases, or adjust the explanation without starting a new investigation.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::Save,
                "Markdown",
                GuideBadgeTone::Green,
                "Copy or Save as Markdown",
                "Use Copy in the Investigation header to copy the raw Markdown, or click Save as Markdown in the footer to write a .md file to disk.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::Square,
                "Cancel",
                GuideBadgeTone::Amber,
                "Cancel Active Turn or Reset",
                "Click Cancel while Copilot is working to abort a turn and restore your draft input, or use Details in the context bar to review your original prompt.",
            ),
        ],
        tip: Some("Reopen this guide anytime via the ? button in the header."),
    },
];

pub static GUIDE: ToolGuide = ToolGuide {
    title: "Code Explainer Guide",
    steps: STEPS,
};
