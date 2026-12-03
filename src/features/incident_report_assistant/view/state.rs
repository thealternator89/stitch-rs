use crate::ui::components::ChatSender;

pub(super) const TOOL_NAME: &str = "Incident Writer";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    Idle,
    Interviewing,
    ReportReady,
}

#[derive(Debug, Clone)]
pub(super) enum FeedItem {
    Status(String),
    Chat {
        uid: usize,
        sender: ChatSender,
        text: String,
    },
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
    pub(super) question_required: bool,
    pub(super) draft_reply: Option<String>,
    pub(super) draft_refinement: Option<String>,
}
