use chrono::{DateTime, Local};
use gpui_kit::component::input::{Rope, RopeExt as _};
use gpui_kit::{Context, Window};

use crate::features::solution_designer::prompts::LineSelection;
use crate::features::solution_designer::service::DesignStartRequest;
use crate::features::solution_designer::storage::ReportedArea;
use crate::ui::components::ChatSender;

use super::SolutionDesignerView;

pub(super) const TOOL_NAME: &str = "Solution Designer";
pub(super) const AUTOSAVE_DEBOUNCE_MS: u64 = 650;

pub(super) type LeaveInterviewCallback =
    std::rc::Rc<dyn Fn(&mut SolutionDesignerView, &mut Window, &mut Context<SolutionDesignerView>)>;

/// Converts a UTF-8 byte range in `rope` into a 1-based inclusive [`LineSelection`].
///
/// Returns `None` for collapsed/empty selections, and excludes a trailing line when the
/// selection ends right at column 0 of a subsequent line (e.g. `Shift+Down` or dragging
/// across a line's trailing newline).
pub(super) fn line_selection_from_rope(
    rope: &Rope,
    range: std::ops::Range<usize>,
) -> Option<LineSelection> {
    let (start, end) = if range.start <= range.end {
        (range.start, range.end)
    } else {
        (range.end, range.start)
    };
    let len = rope.len();
    let start = start.min(len);
    let end = end.min(len);
    if start >= end {
        return None;
    }
    let start_point = rope.offset_to_point(start);
    let end_point = rope.offset_to_point(end);
    let end_row = if end_point.column == 0 && end_point.row > start_point.row {
        end_point.row - 1
    } else {
        end_point.row
    };
    LineSelection::new(start_point.row + 1, end_row + 1)
}

pub(super) fn format_rfc3339_short(raw: &str) -> String {
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Local).format("%b %d, %H:%M").to_string())
        .unwrap_or_else(|_| "-".to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum DocViewMode {
    #[default]
    Rendered,
    Code,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum AutosaveState {
    #[default]
    Idle,
    Saving,
    Saved,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ViewScreen {
    Landing,
    Workspace,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum SelectedTarget {
    Readme,
    Area(String),
    NewAreaForm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WorkspaceStage {
    Viewing,
    Interviewing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ActiveSessionContext {
    GroundRules,
    ReadmeRefine,
    AreaDesign(String),
    NewArea {
        title: String,
        suggested_file: String,
    },
    AreaRefine(String),
}

impl ActiveSessionContext {
    pub(super) fn label(&self) -> String {
        match self {
            Self::GroundRules => "Ground Rules Session".to_string(),
            Self::ReadmeRefine => "Refining Overview & Ground Rules".to_string(),
            Self::AreaDesign(_) => "Area Design Session".to_string(),
            Self::NewArea { title, .. } => format!("New Area: {title}"),
            Self::AreaRefine(_) => "Refining Design Area".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub(super) enum FeedItem {
    Status(String),
    Chat {
        uid: usize,
        sender: ChatSender,
        text: String,
        attachment_label: Option<String>,
    },
}

#[derive(Debug, Clone)]
pub(super) enum RetryableTurn {
    Start(Box<DesignStartRequest>),
    Answer {
        prompt: String,
        is_pause_save: bool,
    },
}

pub(super) struct SessionCompletePayload {
    pub(super) file: Option<String>,
    pub(super) summary: Option<String>,
    pub(super) project_summary: Option<String>,
    pub(super) areas: Vec<ReportedArea>,
    pub(super) is_partial: bool,
}

#[derive(Debug, Clone)]
pub(super) struct TurnRollbackSnapshot {
    pub(super) feed_len: usize,
    pub(super) stage: WorkspaceStage,
    pub(super) is_waiting_for_user: bool,
    pub(super) suggestions: Vec<String>,
    pub(super) draft_reply: Option<String>,
    pub(super) draft_refinement: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::reversed_empty_ranges)]
    fn line_selection_from_rope_handles_empty_single_and_multiline_ranges() {
        let empty = Rope::from("");
        assert_eq!(line_selection_from_rope(&empty, 0..0), None);

        let rope = Rope::from("first line\nsecond line\nthird line\n");
        // Collapsed caret
        assert_eq!(line_selection_from_rope(&rope, 3..3), None);

        // Partial single-line selection
        assert_eq!(
            line_selection_from_rope(&rope, 0..5),
            LineSelection::new(1, 1)
        );

        // Full single-line selection ending right at column 0 of line 2 (trailing '\n')
        assert_eq!(
            line_selection_from_rope(&rope, 0..11),
            LineSelection::new(1, 1)
        );

        // Multi-line mid-line to mid-line
        assert_eq!(
            line_selection_from_rope(&rope, 6..28),
            LineSelection::new(1, 3)
        );

        // Multi-line ending at column 0 of line 4 (select-all with trailing '\n')
        assert_eq!(
            line_selection_from_rope(&rope, 0..rope.len()),
            LineSelection::new(1, 3)
        );

        // Reversed and out-of-bounds range
        assert_eq!(
            line_selection_from_rope(&rope, 999..12),
            LineSelection::new(2, 3)
        );
    }

    #[test]
    fn line_selection_from_rope_handles_crlf_utf8_and_blank_lines() {
        let crlf = Rope::from("alpha\r\nbeta\r\ngamma");
        // Selecting "alpha\r\n" ends at column 0 of row 1
        assert_eq!(
            line_selection_from_rope(&crlf, 0..7),
            LineSelection::new(1, 1)
        );
        assert_eq!(
            line_selection_from_rope(&crlf, 7..14),
            LineSelection::new(2, 3)
        );

        let utf8 = Rope::from("héllo 🌍\nworld");
        assert_eq!(
            line_selection_from_rope(&utf8, 0.."héllo 🌍".len()),
            LineSelection::new(1, 1)
        );

        let blank = Rope::from("a\n\nb");
        // Selecting the blank line's '\n' (offset 2..3 -> row 1 col 0 to row 2 col 0)
        assert_eq!(
            line_selection_from_rope(&blank, 2..3),
            LineSelection::new(2, 2)
        );
    }
}
