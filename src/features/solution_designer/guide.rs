use gpui_kit::assets::IconName as LucideIcon;

use crate::ui::components::tool_guide::{
    GuideBadgeTone, GuideCalloutItem, ToolGuide, ToolGuideStep,
};

static STEPS: &[ToolGuideStep] = &[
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
            GuideCalloutItem::icon(
                LucideIcon::FolderOpen,
                "Lives on Disk as Plain Markdown",
                "Each project is a subfolder inside your Solution Design Directory containing README.md, one Markdown file per area, and a .stitch.json metadata file.",
            ),
            GuideCalloutItem::icon(
                LucideIcon::BookOpen,
                "Shared Context Across Documents",
                "Copilot reads README.md and sibling area docs during every session so decisions made in one area stay consistent across the whole system.",
            ),
            GuideCalloutItem::icon(
                LucideIcon::Layers,
                "Built for Modular Specs",
                "Break large initiatives into focused Design Areas (e.g., Auth, Data Model, Ingestion) rather than one massive document.",
            ),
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
            GuideCalloutItem::icon(
                LucideIcon::FileText,
                "Initial Working Context",
                "Brain-dump your goals, scale targets, constraints, non-goals, and rough architectural thoughts in the Create modal. More context means fewer basic questions.",
            ),
            GuideCalloutItem::icon(
                LucideIcon::MessagesSquare,
                "What the Interview Aligns On",
                "Copilot asks one focused question at a time to pin down system boundaries, key constraints, and how to split the solution into Design Areas.",
            ),
            GuideCalloutItem::icon(
                LucideIcon::Folder,
                "What It Generates",
                "Completing Ground Rules writes Overview & Ground Rules (README.md) and creates stub .md files for each planned Design Area in the left sidebar.",
            ),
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
            GuideCalloutItem::icon(
                LucideIcon::Sparkles,
                "Suggested Answer Chips",
                "Each question includes clickable quick answers with Copilot's recommended choice listed first. Click a chip or type your own answer.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::SkipForward,
                "Proceed",
                GuideBadgeTone::Primary,
                "Finish Early with Recommendations",
                "Want Copilot to wrap up now? Click Proceed to draft the full Markdown document using recommended defaults, logging unconfirmed choices under Risks & Open Questions.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::Save,
                "Save & Pause",
                GuideBadgeTone::Amber,
                "Pause Without Guessing",
                "Writes only confirmed decisions plus a Remaining Interview Topics section to disk, marking the area Active so you can pick up later via Continue Interview.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::X,
                "End Session",
                GuideBadgeTone::Muted,
                "Discard In-Memory Q&A",
                "Closes the current interview transcript without writing unconfirmed changes (any Markdown already saved on disk is preserved).",
            ),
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
            GuideCalloutItem::leading_badge(
                "Planned",
                GuideBadgeTone::Muted,
                "Stub Created",
                "Area is scaffolded from Ground Rules or added manually, ready for its initial design interview.",
            ),
            GuideCalloutItem::leading_badge(
                "Active",
                GuideBadgeTone::Amber,
                "Interview Paused",
                "Partial decisions are saved on disk. Click Continue Interview to resolve remaining topics, or Mark as Drafted when ready.",
            ),
            GuideCalloutItem::leading_badge(
                "Drafted",
                GuideBadgeTone::Indigo,
                "Full Draft Written",
                "Switch to Code view to edit Markdown directly (with autosave), click Refine for AI revisions, or Re-design (Q&A) for a fresh interview.",
            ),
            GuideCalloutItem::leading_badge(
                "Finalized",
                GuideBadgeTone::Green,
                "Signed Off",
                "Marks the area complete. You can click Reopen as Draft anytime if requirements evolve.",
            ),
        ],
        tip: Some(
            "Pro tip: In Code view, highlight specific lines and click Attach Lines to Refine (or right-click) to scope Copilot's edits to just that section. Reopen this guide anytime via the ? button in the header.",
        ),
    },
];

pub static GUIDE: ToolGuide = ToolGuide {
    title: "Solution Designer Guide",
    steps: STEPS,
};
