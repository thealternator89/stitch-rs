use chrono::{Local, TimeZone as _};
use gpui_kit::SharedString;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::select::SelectItem;

use crate::infrastructure::database::DbSession;
use crate::ui::components::cache_percentage;

pub(super) const ALL_TOOLS_VALUE: &str = "__all__";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryKpiSummary {
    pub total_runs: usize,
    pub total_input_tokens: u64,
    pub total_output_tokens: u64,
    pub total_cached_tokens: u64,
    pub cache_savings_pct: u64,
}

/// Computes the 4 KPI summary metrics across a slice of sessions.
pub fn compute_kpi_summary(sessions: &[DbSession]) -> HistoryKpiSummary {
    let total_runs = sessions.len();
    let total_input_tokens: u64 = sessions.iter().map(DbSession::total_input_tokens).sum();
    let total_output_tokens: u64 = sessions.iter().map(DbSession::total_output_tokens).sum();
    let total_cached_tokens: u64 = sessions
        .iter()
        .map(DbSession::total_cache_read_tokens)
        .sum();
    let cache_savings_pct = cache_percentage(total_cached_tokens, total_input_tokens);
    HistoryKpiSummary {
        total_runs,
        total_input_tokens,
        total_output_tokens,
        total_cached_tokens,
        cache_savings_pct,
    }
}

/// Filters sessions by tool name (`ALL_TOOLS_VALUE` or exact tool name) and case-insensitive search query
/// across `context_reference`, `ai_output`, `pushed`, and `tool_name`.
pub fn filter_history_sessions(
    sessions: &[DbSession],
    tool_filter: &str,
    search_query: &str,
) -> Vec<DbSession> {
    let query = search_query.trim().to_ascii_lowercase();
    let filter_by_tool = !tool_filter.is_empty() && tool_filter != ALL_TOOLS_VALUE;

    sessions
        .iter()
        .filter(|session| {
            if filter_by_tool && !session.tool_name.eq_ignore_ascii_case(tool_filter) {
                return false;
            }
            if query.is_empty() {
                return true;
            }
            let ctx_match = session
                .context_reference
                .as_deref()
                .is_some_and(|s| s.to_ascii_lowercase().contains(&query));
            let out_match = session
                .ai_output
                .as_deref()
                .is_some_and(|s| s.to_ascii_lowercase().contains(&query));
            let push_match = session
                .pushed
                .as_deref()
                .is_some_and(|s| s.to_ascii_lowercase().contains(&query));
            let tool_match = session.tool_name.to_ascii_lowercase().contains(&query);
            ctx_match || out_match || push_match || tool_match
        })
        .cloned()
        .collect()
}

/// Computes the visual bar proportions for the **Context Size Relative Visualizer**:
/// - `bar_width_fraction`: scaled relative to `max_session_tokens` across the filtered list, with a minimum 6% width (`0.06`) when `session_tokens > 0`.
/// - `input_fraction` & `output_fraction`: proportional split between green (`input_tokens`) and cyan (`output_tokens`).
pub fn compute_visualizer_fractions(
    input_tokens: u64,
    output_tokens: u64,
    max_session_tokens: u64,
) -> (f32, f32, f32) {
    let total = input_tokens + output_tokens;
    if total == 0 || max_session_tokens == 0 {
        return (0.0, 0.0, 0.0);
    }
    let raw_width = (total as f64 / max_session_tokens as f64) as f32;
    let bar_width = raw_width.clamp(0.06, 1.0);
    let in_frac = (input_tokens as f64 / total as f64) as f32;
    let out_frac = (1.0 - in_frac).max(0.0);
    (bar_width, in_frac, out_frac)
}

pub(super) fn format_timestamp_ms(timestamp_ms: i64) -> String {
    match Local.timestamp_millis_opt(timestamp_ms).single() {
        Some(dt) => dt.format("%b %d, %Y %H:%M").to_string(),
        None => "-".to_string(),
    }
}

pub(super) fn icon_for_tool(tool_name: &str) -> LucideIcon {
    let lower = tool_name.to_ascii_lowercase();
    if lower.contains("explainer") {
        LucideIcon::BookOpen
    } else if lower.contains("solution") || lower.contains("design") {
        LucideIcon::Layers
    } else if lower.contains("pr") || lower.contains("review") {
        LucideIcon::GitPullRequest
    } else if lower.contains("story writer") {
        LucideIcon::FileText
    } else if lower.contains("test case") {
        LucideIcon::ClipboardCheck
    } else if lower.contains("elaborat") {
        LucideIcon::MessageSquareText
    } else if lower.contains("t-shirt") || lower.contains("estimat") {
        LucideIcon::Shirt
    } else if lower.contains("incident") {
        LucideIcon::TriangleAlert
    } else {
        LucideIcon::ChartBar
    }
}

#[derive(Debug, Clone)]
pub(super) struct ToolFilterOption {
    value: String,
    label: SharedString,
}

impl SelectItem for ToolFilterOption {
    type Value = String;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn value(&self) -> &Self::Value {
        &self.value
    }
}

pub(super) fn build_tool_select_items(sessions: &[DbSession]) -> Vec<ToolFilterOption> {
    let mut names = vec![
        "T-Shirt Size Estimator".to_string(),
        "Story Writer".to_string(),
        "Test Case Writer".to_string(),
        "Story Elaborator".to_string(),
        "Code Explainer".to_string(),
        "PR Reviewer".to_string(),
    ];
    for s in sessions {
        if !names.iter().any(|n| n.eq_ignore_ascii_case(&s.tool_name)) {
            names.push(s.tool_name.clone());
        }
    }

    let mut items = Vec::with_capacity(names.len() + 1);
    items.push(ToolFilterOption {
        value: ALL_TOOLS_VALUE.to_string(),
        label: SharedString::from("All Tools"),
    });
    for name in names {
        items.push(ToolFilterOption {
            value: name.clone(),
            label: SharedString::from(name),
        });
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::database::DbLlmUsage;

    fn sample_sessions() -> Vec<DbSession> {
        vec![
            DbSession {
                id: 1,
                tool_name: "PR Reviewer".to_string(),
                context_reference: Some("PR - 42".to_string()),
                timestamp: 1_700_000_500_000,
                ai_output: Some("5 comments".to_string()),
                pushed: Some("2 PR comment(s)".to_string()),
                llm_usages: vec![
                    DbLlmUsage {
                        id: 1,
                        session_id: 1,
                        label: "Phase: Security".to_string(),
                        model: "gpt-5".to_string(),
                        input_tokens: 6_000,
                        output_tokens: 2_000,
                        cache_read_tokens: 3_000,
                        cost: 0.08,
                        multiplier: Some(1.0),
                    },
                    DbLlmUsage {
                        id: 2,
                        session_id: 1,
                        label: "Critic Phase".to_string(),
                        model: "claude-sonnet-4.5".to_string(),
                        input_tokens: 4_000,
                        output_tokens: 1_000,
                        cache_read_tokens: 1_000,
                        cost: 0.05,
                        multiplier: Some(1.5),
                    },
                ],
            },
            DbSession {
                id: 2,
                tool_name: "Story Writer".to_string(),
                context_reference: Some("Confluence - 9912".to_string()),
                timestamp: 1_700_000_000_000,
                ai_output: Some("3 stories".to_string()),
                pushed: Some("1 story".to_string()),
                llm_usages: vec![DbLlmUsage {
                    id: 3,
                    session_id: 2,
                    label: "Story Generation".to_string(),
                    model: "gpt-4.1".to_string(),
                    input_tokens: 10_000,
                    output_tokens: 2_000,
                    cache_read_tokens: 6_000,
                    cost: 0.10,
                    multiplier: Some(1.0),
                }],
            },
        ]
    }

    #[test]
    fn compute_kpi_summary_aggregates_runs_tokens_and_cache_savings() {
        let sessions = sample_sessions();
        let kpi = compute_kpi_summary(&sessions);
        assert_eq!(kpi.total_runs, 2);
        assert_eq!(kpi.total_input_tokens, 20_000);
        assert_eq!(kpi.total_output_tokens, 5_000);
        assert_eq!(kpi.total_cached_tokens, 10_000);
        assert_eq!(kpi.cache_savings_pct, 50);
    }

    #[test]
    fn filter_history_sessions_filters_by_tool_and_query() {
        let sessions = sample_sessions();

        let all = filter_history_sessions(&sessions, ALL_TOOLS_VALUE, "");
        assert_eq!(all.len(), 2);

        let by_tool = filter_history_sessions(&sessions, "PR Reviewer", "");
        assert_eq!(by_tool.len(), 1);
        assert_eq!(by_tool[0].id, 1);

        let by_context = filter_history_sessions(&sessions, ALL_TOOLS_VALUE, "9912");
        assert_eq!(by_context.len(), 1);
        assert_eq!(by_context[0].id, 2);

        let by_pushed = filter_history_sessions(&sessions, ALL_TOOLS_VALUE, "pr comment");
        assert_eq!(by_pushed.len(), 1);
        assert_eq!(by_pushed[0].id, 1);
    }

    #[test]
    fn compute_visualizer_fractions_enforces_minimum_width_and_split() {
        assert_eq!(compute_visualizer_fractions(0, 0, 10_000), (0.0, 0.0, 0.0));

        //Tiny non-zero session clamps to 6% min visual width
        let (width, in_f, out_f) = compute_visualizer_fractions(75, 25, 100_000);
        assert!((width - 0.06).abs() < 1e-5);
        assert!((in_f - 0.75).abs() < 1e-5);
        assert!((out_f - 0.25).abs() < 1e-5);

        // Max session has 100% width
        let (width, in_f, out_f) = compute_visualizer_fractions(8_000, 2_000, 10_000);
        assert!((width - 1.0).abs() < 1e-5);
        assert!((in_f - 0.8).abs() < 1e-5);
        assert!((out_f - 0.2).abs() < 1e-5);
    }
}
