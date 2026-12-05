use gpui_kit::assets::IconName as LucideIcon;

use crate::ui::components::tool_guide::{
    GuideBadgeTone, GuideCalloutItem, ToolGuide, ToolGuideStep,
};

static STEPS: &[ToolGuideStep] = &[
    ToolGuideStep {
        nav_label: "Overview",
        title: "How Diagram Builder Works",
        summary: "Describe a system or flow in plain English—or point at a local codebase—and Diagram Builder renders a live Mermaid diagram you can iterate on and export.",
        icon: LucideIcon::Route,
        flow_stages: &["1. Describe", "2. Generate", "3. Iterate", "4. Export"],
        items: &[
            GuideCalloutItem::icon(
                LucideIcon::Sparkles,
                "One-Sided Generation",
                "Unlike Stitch's interview tools, Copilot skips back-and-forth Q&A and immediately drafts a complete Mermaid diagram (flowcharts, sequences, ER, state machines, C4, and more) using sensible defaults.",
            ),
            GuideCalloutItem::icon(
                LucideIcon::FolderOpen,
                "Optional Read-Only Codebase Grounding",
                "Attach a local project directory on the start screen so Copilot can inspect real modules, data models, and call chains without modifying any files.",
            ),
            GuideCalloutItem::icon(
                LucideIcon::Check,
                "Local Validation & Auto-Fix",
                "Every diagram is parsed and rendered locally before display. If Mermaid syntax fails, Copilot automatically repairs it up to 3 times before surfacing a Retry Fix banner and broken source viewer.",
            ),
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
            GuideCalloutItem::with_badge(
                LucideIcon::Undo2,
                "Cmd/Ctrl+Z",
                GuideBadgeTone::Indigo,
                "Snapshot Undo & Redo",
                "Every valid render is saved in history. Use the toolbar buttons—or Cmd/Ctrl+Z and Cmd/Ctrl+Shift+Z outside the text box—to step through versions; sending a new change branches from the active snapshot.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::Eye,
                "Pan & Zoom",
                GuideBadgeTone::Primary,
                "Diagram / Code & Canvas Controls",
                "Toggle between the rendered preview and Mermaid source. Drag the canvas to pan, scroll (or use − / +) to zoom from 20% to 400%, and click the zoom readout to reset to Fit.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::Sun,
                "Light / Dark",
                GuideBadgeTone::Amber,
                "Independent Diagram Theme",
                "Toggle Light / Dark in the toolbar to re-render previews and exported SVG/PNG assets independently of Stitch's app theme.",
            ),
            GuideCalloutItem::with_badge(
                LucideIcon::Copy,
                "MMD / SVG / PNG",
                GuideBadgeTone::Green,
                "Copy or Save in 3 Formats",
                "Use Copy for Mermaid syntax or a PNG image on your clipboard, or Save to export .mmd, .svg, or .png files.",
            ),
        ],
        tip: Some(
            "Click Cancel while Copilot is working to abort a turn and restore your draft prompt without losing the previous diagram. Reopen this guide anytime via the ? button in the header.",
        ),
    },
];

pub static GUIDE: ToolGuide = ToolGuide {
    title: "Diagram Builder Guide",
    steps: STEPS,
};
