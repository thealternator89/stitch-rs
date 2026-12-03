use crate::features::diagram_builder::service::DiagramStartRequest;

pub(super) const TOOL_NAME: &str = "Diagram Builder";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ViewScreen {
    Start,
    Workspace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DiagramPanelMode {
    Diagram,
    Code,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OpenMenu {
    Copy,
    Save,
}

#[derive(Debug, Clone)]
pub(super) enum FeedItem {
    UserPrompt(String),
    Status { text: String, is_error: bool },
}

#[derive(Debug, Clone)]
pub(super) struct FailedValidation {
    pub(super) broken_mermaid: String,
    pub(super) error: String,
    pub(super) attempts: usize,
}

#[derive(Debug, Clone)]
pub(super) enum RetryableTurn {
    Start(Box<DiagramStartRequest>),
    Change {
        prompt: String,
        current_mermaid: Option<String>,
    },
    RetryFix {
        broken_mermaid: String,
        error: String,
    },
}

#[derive(Debug, Clone)]
pub(super) struct TurnRollbackSnapshot {
    pub(super) feed_len: usize,
    pub(super) failed_validation: Option<FailedValidation>,
    pub(super) draft_change: Option<String>,
}
