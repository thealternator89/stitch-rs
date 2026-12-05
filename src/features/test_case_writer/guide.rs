use gpui_kit::assets::IconName as LucideIcon;

use crate::ui::components::tool_guide::{
    GuideBadgeTone, GuideCalloutItem, ToolGuide, ToolGuideStep,
};

static STEPS: &[ToolGuideStep] = &[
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
            GuideCalloutItem::icon(
                LucideIcon::Search,
                "Search & Preview Your Ticket",
                "Find a ticket by title, text, or ID in Ticket Search, and optionally click Fetch to preview its description before generating.",
            ),
            GuideCalloutItem::icon(
                LucideIcon::Sparkles,
                "Additional Context & Streaming Table",
                "Add focus areas such as edge cases or accessibility in Additional Context (Optional), then click Generate Test Cases to stream TC-1, TC-2, … rows live.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::X,
                "Cancel",
                GuideBadgeTone::Amber,
                "Abort an Active Run",
                "Click Cancel in the context bar while Copilot is streaming to stop generation and keep any rows already parsed.",
            ),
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
            GuideCalloutItem::with_badge(
                LucideIcon::ArrowUpDown,
                "Alt+↑ / ↓",
                GuideBadgeTone::Indigo,
                "Select & Reorder Rows",
                "Click a row (or press ↑ / ↓) to select it, then drag the grip handle, click ↑ / ↓, or press Alt+↑ / Alt+↓ to reorder. TC-* IDs renumber automatically.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::Trash,
                "Undo",
                GuideBadgeTone::Amber,
                "Soft-Delete & Restore",
                "Delete unwanted rows without losing them immediately—click Undo on any deleted row to restore it to the active table.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::Copy,
                "Copy Table",
                GuideBadgeTone::Primary,
                "Copy as Markdown Table",
                "Click Copy Table in the toolbar to copy all active test cases as a formatted Markdown table to your clipboard.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::MessageSquare,
                "Comment / Task",
                GuideBadgeTone::Green,
                "Publish Back to Ticket",
                "Use Add as Comment to post the test table on the ticket, or Add as Testing Task to create a linked testing task.",
            ),
        ],
        tip: Some(
            "If your issue tracker is not configured yet, click Connectors in the header to open Settings. Reopen this guide anytime via the ? button in the header.",
        ),
    },
];

pub static GUIDE: ToolGuide = ToolGuide {
    title: "Test Case Writer Guide",
    steps: STEPS,
};
