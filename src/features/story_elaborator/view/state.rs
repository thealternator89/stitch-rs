use crate::ui::components::ChatSender;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ElaboratorStage {
    Idle,
    Elaborating,
    PlanCompleted,
}

#[derive(Debug, Clone)]
pub(super) enum FeedItem {
    Status {
        text: String,
    },
    Chat {
        uid: usize,
        sender: ChatSender,
        text: String,
    },
    RefinedPlan {
        uid: usize,
        markdown: String,
        expanded: bool,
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
    pub(super) stage: ElaboratorStage,
    pub(super) is_waiting_for_user: bool,
    pub(super) suggestions: Vec<String>,
    pub(super) draft_reply: Option<String>,
    pub(super) draft_refinement: Option<String>,
}
