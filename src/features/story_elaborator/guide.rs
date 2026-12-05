use gpui_kit::assets::IconName as LucideIcon;

use crate::ui::components::tool_guide::{
    GuideBadgeTone, GuideCalloutItem, ToolGuide, ToolGuideStep,
};

static STEPS: &[ToolGuideStep] = &[
    ToolGuideStep {
        nav_label: "Overview",
        title: "How Story Elaborator Works",
        summary: "Story Elaborator turns a ticket into an actionable Markdown implementation plan through a focused, multi-turn Q&A—grounded in your local codebase when attached.",
        icon: LucideIcon::MessageSquareText,
        flow_stages: &["1. Select Ticket", "2. Q&A", "3. Refine Plan", "4. Publish"],
        items: &[
            GuideCalloutItem::icon(
                LucideIcon::Search,
                "Search & Preview Your Ticket",
                "Find a ticket by title, text, or ID in Ticket Search, and optionally click Fetch to preview its description before starting.",
            ),
            GuideCalloutItem::icon(
                LucideIcon::FolderOpen,
                "Optional Read-Only Codebase & Worktrees",
                "Attach a Local Repository Path so Copilot can inspect real modules read-only (in an isolated Git worktree on your chosen Git Branch when enabled), or leave it blank for Ticket-only mode.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::Rocket,
                "Start Elaboration",
                GuideBadgeTone::Primary,
                "Optional Context & Launch",
                "Add constraints or architectural preferences in Additional Context (Optional), pick a Copilot Model, and click Start Elaboration.",
            ),
        ],
        tip: Some(
            "Expand Details in the context bar anytime to inspect the fetched ticket, repository, and prompt context.",
        ),
    },
    ToolGuideStep {
        nav_label: "Q&A & Publish",
        title: "Clarifying Q&A, Refining & Publishing",
        summary: "Answer Copilot's clarifying questions, iterate on the generated implementation plan, and post it straight to the ticket.",
        icon: LucideIcon::FileCheck,
        flow_stages: &[],
        items: &[
            GuideCalloutItem::icon(
                LucideIcon::Sparkles,
                "Clarifying Q&A with Suggestion Chips",
                "Copilot asks one question at a time when requirements or design choices are ambiguous. Click a suggested answer chip or type your own reply and press Enter.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::Square,
                "Cancel",
                GuideBadgeTone::Amber,
                "Abort Turn or Stop Session",
                "Click Cancel beside the input to abort an active Copilot turn, or use Cancel in the top context bar to stop the session and clean up any temporary worktree.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::Pencil,
                "Refine Plan",
                GuideBadgeTone::Indigo,
                "Targeted Plan Revisions",
                "Once the plan is ready, click Refine Plan in the footer to request changes or expansions; previous plan drafts remain collapsible in the session feed.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::MessageSquare,
                "Copy / Post",
                GuideBadgeTone::Green,
                "Copy or Post to Ticket",
                "Use Copy Plan in the session header to copy the Markdown, or click Add as Comment on Ticket in the footer to publish it directly to Azure DevOps or GitHub.",
            ),
        ],
        tip: Some(
            "If your issue tracker is not configured yet, click Connectors in the header to open Settings. Reopen this guide anytime via the ? button in the header.",
        ),
    },
];

pub static GUIDE: ToolGuide = ToolGuide {
    title: "Story Elaborator Guide",
    steps: STEPS,
};
