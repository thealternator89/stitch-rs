use gpui_kit::assets::IconName as LucideIcon;

use crate::ui::components::tool_guide::{
    GuideBadgeTone, GuideCalloutItem, ToolGuide, ToolGuideStep,
};

static STEPS: &[ToolGuideStep] = &[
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
            GuideCalloutItem::icon(
                LucideIcon::Search,
                "Confluence Page & Parent Feature",
                "Search Page Search (Confluence) by title or numeric ID and pick a parent item in Feature ID / Search. Click Fetch on either field to preview its contents first.",
            ),
            GuideCalloutItem::icon(
                LucideIcon::Sparkles,
                "Optional Context & Live Streaming",
                "Use Additional Context (Optional) to guide scope or how stories should be split, then click Generate Stories. Cards stream into Generated Stories as Copilot produces them.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::X,
                "Cancel",
                GuideBadgeTone::Amber,
                "Stop Generation Anytime",
                "Click Cancel in the context bar while Copilot is running to abort the active generation without losing cards already streamed.",
            ),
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
            GuideCalloutItem::with_badge(
                LucideIcon::Pencil,
                "Edit",
                GuideBadgeTone::Primary,
                "Inline Card Editor",
                "Click Edit on any uncreated card to update its Title, Description, Acceptance Criteria, or Notes, then click Save Changes (marks the card Edited).",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::Trash,
                "Discard",
                GuideBadgeTone::Muted,
                "Skip Unwanted Stories",
                "Click Discard to mark a card Discarded and collapse it, or use Collapse / Expand to keep long story lists tidy.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::Plus,
                "Create Story",
                GuideBadgeTone::Green,
                "Publish Under Parent Feature",
                "Click Create Story on a card to create the ticket in Azure DevOps or GitHub linked to your parent feature, updating the card badge to Created #<id>.",
            ),
        ],
        tip: Some(
            "If a connector is missing, click Connectors in the header to configure Atlassian Confluence and Azure DevOps or GitHub. Reopen this guide anytime via the ? button in the header.",
        ),
    },
];

pub static GUIDE: ToolGuide = ToolGuide {
    title: "Story Writer Guide",
    steps: STEPS,
};
