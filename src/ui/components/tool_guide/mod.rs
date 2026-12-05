mod modal;
mod types;

use crate::app_state::ActiveView;

pub use modal::{open_tool_guide_modal, render_tool_guide_button};
pub use types::{GuideBadgePlacement, GuideBadgeTone, GuideCalloutItem, ToolGuide, ToolGuideStep};

pub fn tool_guide_for(view: ActiveView) -> Option<&'static ToolGuide> {
    match view {
        ActiveView::TShirtEstimator => Some(&crate::features::tshirt_estimator::guide::GUIDE),
        ActiveView::SolutionDesigner => Some(&crate::features::solution_designer::guide::GUIDE),
        ActiveView::DiagramBuilder => Some(&crate::features::diagram_builder::guide::GUIDE),
        ActiveView::CodeExplainer => Some(&crate::features::code_explainer::guide::GUIDE),
        ActiveView::PrReviewer => Some(&crate::features::pr_reviewer::guide::GUIDE),
        ActiveView::IncidentReportAssistant => {
            Some(&crate::features::incident_report_assistant::guide::GUIDE)
        }
        ActiveView::StoryWriter => Some(&crate::features::story_writer::guide::GUIDE),
        ActiveView::StoryElaborator => Some(&crate::features::story_elaborator::guide::GUIDE),
        ActiveView::TestCaseWriter => Some(&crate::features::test_case_writer::guide::GUIDE),
        _ => None,
    }
}

pub fn has_tool_guide(view: ActiveView) -> bool {
    tool_guide_for(view).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_valid_guide(view: ActiveView, expected_steps: usize) {
        assert!(has_tool_guide(view));
        let guide = tool_guide_for(view).expect("tool guide");
        assert!(!guide.title.trim().is_empty());
        assert_eq!(guide.steps.len(), expected_steps);
        assert!(!guide.steps[0].flow_stages.is_empty());

        for step in guide.steps {
            assert!(!step.nav_label.trim().is_empty());
            assert!(!step.title.trim().is_empty());
            assert!(!step.summary.trim().is_empty());
            assert!(!step.items.is_empty());
            for item in step.items {
                assert!(!item.title.trim().is_empty());
                assert!(!item.description.trim().is_empty());
                if item.badge_placement == GuideBadgePlacement::LeadingFixed {
                    assert!(item.badge.is_some());
                }
            }
        }
    }

    #[test]
    fn solution_designer_guide_has_four_non_empty_steps() {
        assert_valid_guide(ActiveView::SolutionDesigner, 4);
    }

    #[test]
    fn diagram_builder_guide_has_two_non_empty_steps() {
        assert_valid_guide(ActiveView::DiagramBuilder, 2);
    }

    #[test]
    fn tshirt_estimator_guide_has_two_non_empty_steps() {
        assert_valid_guide(ActiveView::TShirtEstimator, 2);
    }

    #[test]
    fn code_explainer_guide_has_two_non_empty_steps() {
        assert_valid_guide(ActiveView::CodeExplainer, 2);
    }

    #[test]
    fn pr_reviewer_guide_has_four_non_empty_steps() {
        assert_valid_guide(ActiveView::PrReviewer, 4);
    }

    #[test]
    fn incident_writer_guide_has_two_non_empty_steps() {
        assert_valid_guide(ActiveView::IncidentReportAssistant, 2);
    }

    #[test]
    fn story_writer_guide_has_two_non_empty_steps() {
        assert_valid_guide(ActiveView::StoryWriter, 2);
    }

    #[test]
    fn story_elaborator_guide_has_two_non_empty_steps() {
        assert_valid_guide(ActiveView::StoryElaborator, 2);
    }

    #[test]
    fn test_case_writer_guide_has_two_non_empty_steps() {
        assert_valid_guide(ActiveView::TestCaseWriter, 2);
    }

    #[test]
    fn other_views_return_none_until_authored() {
        assert!(!has_tool_guide(ActiveView::Settings));
        assert!(tool_guide_for(ActiveView::Settings).is_none());
    }
}
