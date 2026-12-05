use gpui_kit::assets::IconName as LucideIcon;

use crate::ui::components::tool_guide::{
    GuideBadgeTone, GuideCalloutItem, ToolGuide, ToolGuideStep,
};

static STEPS: &[ToolGuideStep] = &[
    ToolGuideStep {
        nav_label: "Overview",
        title: "How Incident Writer Works",
        summary: "Turn unstructured incident notes into a blameless Markdown incident report. Copilot runs a focused, one-question-at-a-time interview grounded strictly in what you share.",
        icon: LucideIcon::TriangleAlert,
        flow_stages: &["1. Paste Notes", "2. Interview", "3. Refine", "4. Export"],
        items: &[
            GuideCalloutItem::icon(
                LucideIcon::FileText,
                "Start with Unstructured Notes",
                "Paste alerts, timeline notes, Slack threads, customer impact, or suspected cause into What do you know so far?, choose a Copilot Model, and click Start Interview.",
            ),
            GuideCalloutItem::icon(
                LucideIcon::MessagesSquare,
                "Purely Conversational & Fact-Grounded",
                "Copilot has no repository or shell access—it interviews you one question at a time and never fabricates unstated timestamps, metrics, owners, or root causes.",
            ),
            GuideCalloutItem::icon(
                LucideIcon::SlidersHorizontal,
                "Blameless Structure & Custom Prompts",
                "Drafts Executive Summary, Impact, Timeline, Root Cause, Resolution, and Action Items by default—or follows your custom instructions and template in Settings.",
            ),
            GuideCalloutItem::icon(
                LucideIcon::Bot,
                "Context Bar & Cancel Controls",
                "Expand Details in the top bar anytime to review your initial incident notes, or click Cancel to abort an active session.",
            ),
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
            GuideCalloutItem::with_badge(
                LucideIcon::Sparkles,
                "I don't know / N/A",
                GuideBadgeTone::Indigo,
                "Suggested Answers & Quick Responses",
                "Click a suggested answer chip or type your own reply (Enter to send). Use I don't know anytime to add [TBD] + Open Questions, or Not Applicable (on optional questions) to exclude the topic entirely.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::SkipForward,
                "Proceed",
                GuideBadgeTone::Primary,
                "Draft Early Anytime",
                "Click Proceed (or type proceed) to stop questioning immediately and generate the report from confirmed facts, marking any remaining gaps with [TBD] under Open Questions.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::Pencil,
                "Refine",
                GuideBadgeTone::Amber,
                "Targeted Post-Draft Revisions",
                "Once the report is ready, click Refine to request changes or expansions; Copilot only asks clarifying questions if your instructions are ambiguous.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::Save,
                "Copy / Save",
                GuideBadgeTone::Green,
                "Copy or Save as Markdown",
                "Click Copy in the pane header to copy the Markdown report to your clipboard, or Save as Markdown in the footer to export a .md file.",
            ),
        ],
        tip: Some(
            "Required questions show a Required badge and hide Not Applicable, while I don't know remains available. Reopen this guide anytime via the ? button in the header.",
        ),
    },
];

pub static GUIDE: ToolGuide = ToolGuide {
    title: "Incident Writer Guide",
    steps: STEPS,
};
