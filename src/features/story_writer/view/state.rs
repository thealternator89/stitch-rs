use gpui_kit::Entity;
use gpui_kit::component::input::{InputState, TextareaState};

use crate::types::StoryData;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StoryWriterStage {
    Idle,
    Workspace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoryCardStatus {
    Draft,
    Creating,
    Created,
    Discarded,
}

pub(super) struct StoryCardEditor {
    pub(super) title_input: Entity<InputState>,
    pub(super) description_input: Entity<TextareaState>,
    pub(super) ac_input: Entity<TextareaState>,
    pub(super) notes_input: Entity<TextareaState>,
}

pub struct StoryCardItem {
    pub id: usize,
    pub story: StoryData,
    pub collapsed: bool,
    pub status: StoryCardStatus,
    pub edited: bool,
    pub(super) editing: Option<StoryCardEditor>,
}

pub(crate) fn upsert_story_in_list(
    stories: &mut Vec<StoryCardItem>,
    next_id: &mut usize,
    story: StoryData,
) {
    if let Some(existing) = stories
        .iter_mut()
        .find(|item| item.story.title == story.title)
    {
        existing.story = story;
        return;
    }
    let id = *next_id;
    *next_id += 1;
    stories.push(StoryCardItem {
        id,
        story,
        collapsed: false,
        status: StoryCardStatus::Draft,
        edited: false,
        editing: None,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upsert_story_deduplicates_by_title_and_preserves_id() {
        let mut stories = Vec::new();
        let mut next_id = 1;

        upsert_story_in_list(
            &mut stories,
            &mut next_id,
            StoryData {
                title: "User Login".to_string(),
                description: "Initial draft".to_string(),
                acceptance_criteria: "* AC 1".to_string(),
                notes: None,
            },
        );
        upsert_story_in_list(
            &mut stories,
            &mut next_id,
            StoryData {
                title: "Password Reset".to_string(),
                description: "Reset flow".to_string(),
                acceptance_criteria: "* AC 2".to_string(),
                notes: Some("Email link".to_string()),
            },
        );
        upsert_story_in_list(
            &mut stories,
            &mut next_id,
            StoryData {
                title: "User Login".to_string(),
                description: "Updated draft".to_string(),
                acceptance_criteria: "* AC 1\n* AC 3".to_string(),
                notes: None,
            },
        );

        assert_eq!(stories.len(), 2);
        assert_eq!(next_id, 3);
        assert_eq!(stories[0].id, 1);
        assert_eq!(stories[0].story.description, "Updated draft");
        assert_eq!(stories[0].story.acceptance_criteria, "* AC 1\n* AC 3");
        assert_eq!(stories[1].id, 2);
    }
}
