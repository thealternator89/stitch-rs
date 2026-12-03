use crate::ui::components::ChatSender;

pub(super) const TOOL_NAME: &str = "Code Explainer";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    Idle,
    Investigating,
    DocReady,
}

#[derive(Debug, Clone)]
pub(super) enum FeedItem {
    Chat {
        uid: usize,
        sender: ChatSender,
        text: String,
    },
    Status(String),
}

#[derive(Debug, Clone)]
pub(super) enum RetryableTurn {
    Start,
    Answer(String),
}

#[derive(Debug, Clone)]
pub(super) struct TurnRollbackSnapshot {
    pub(super) feed_len: usize,
    pub(super) stage: Stage,
    pub(super) is_waiting_for_user: bool,
    pub(super) suggestions: Vec<String>,
    pub(super) draft_reply: Option<String>,
    pub(super) draft_refinement: Option<String>,
}
