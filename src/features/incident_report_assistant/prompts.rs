/// Default Markdown structure and requirements used when no custom template is configured.
pub const DEFAULT_INCIDENT_REPORT_TEMPLATE: &str = r##"# <Incident Title>

| Field | Value |
| --- | --- |
| Date / Time | <Start date/time and timezone> |
| Duration | <Total duration> |
| Severity | <Severity level> |
| Affected Systems / Services | <Impacted services, components, or regions> |
| Status | <Resolved / Mitigated / Investigating> |

## Executive Summary
Concise blameless overview of what happened, user/business impact, and current status.

## Impact
Who and what was affected, scope, customer/internal impact, and key metrics if known.

## Timeline
Chronological bullet list or table of key timestamps (detection, escalation, mitigation, resolution).

## Root Cause
Technical and procedural cause(s) that triggered and enabled the incident (blameless).

## Resolution
Immediate mitigation and permanent fix applied to restore normal service.

## Action Items
Follow-up preventive and corrective tasks with owners and target timelines if known.

## Open Questions
Include ONLY when open questions remain (e.g., items answered "I don't know" or unasked gaps after an early Proceed); omit this section completely if none exist."##;

/// Builds the initial `/grill-me` prompt for the Incident Report Assistant.
pub fn build_incident_report_prompt(
    incident_dump: &str,
    custom_general: &str,
    custom_template: &str,
) -> String {
    let custom_general_trimmed = custom_general.trim();
    let custom_block = if custom_general_trimmed.is_empty() {
        String::new()
    } else {
        format!("\n<custom_instructions>\n{custom_general_trimmed}\n</custom_instructions>\n")
    };

    let dump_trimmed = incident_dump.trim();
    let dump_text = if dump_trimmed.is_empty() {
        "None provided"
    } else {
        dump_trimmed
    };

    let template_trimmed = custom_template.trim();
    let report_template = if template_trimmed.is_empty() {
        DEFAULT_INCIDENT_REPORT_TEMPLATE
    } else {
        template_trimmed
    };

    format!(
        r##"Lead a focused, blameless `/grill-me` interview to turn the user's unstructured incident notes into a clear, accurate Markdown incident report.
{custom_block}
<incident_context>
{dump_text}
</incident_context>

<report_template_and_requirements>
{report_template}
</report_template_and_requirements>

## Environment & Grounding
- Purely conversational: you have **no** codebase, filesystem, command, or issue-tracker access. Do not invoke any file or shell tools; base everything strictly on `<incident_context>` and the user's answers in this conversation.
- Never invent, guess, or fabricate facts, timestamps, metrics, owners, or root causes that were not stated by the user.

## Interview Mechanics
- Ask **one question per turn**, then stop and wait for the user's answer.
- Walk systematically down each branch of the incident (resolving gaps and dependencies) until all relevant sections of `<report_template_and_requirements>` are covered or the user asks to proceed.
- **Fact-grounded, adaptive `suggestedAnswers`**:
  - Provide clickable `suggestedAnswers` only when choices are natural (e.g., severity levels, yes/no, or confirming details inferred from `<incident_context>`).
  - Omit `suggestedAnswers` (or pass `[]`) for open-ended factual questions so you never guess unstated facts.
- **"I don't know" & "Not Applicable" Handling**:
  - The UI automatically provides **"I don't know"** and **"Not Applicable"** buttons on every question unless `"required": true` is set. **Do NOT** include `"I don't know"` or `"Not Applicable"` in `suggestedAnswers`.
  - Set `"required": true` **only** when the answer is truly required to produce a meaningful report; otherwise omit `"required"` or set `"required": false`.
  - If the user answers **"I don't know"** (or indicates they do not know): do not guess or fabricate — place an inline `[TBD]` marker in the relevant section of the report **and** record the unanswered question under `## Open Questions` at the bottom.
  - If the user answers **"Not Applicable"** (or indicates a topic is not applicable): exclude that topic, context, or section from the report **entirely** (do not mention it, do not add `[TBD]`, and do not list it as "out of scope" or "N/A").
- **Early Proceed**: if the user asks to proceed early, stop questioning immediately, draft the report from confirmed facts, mark remaining unasked/missing template details inline with `[TBD]`, and list them under `## Open Questions`.
- Omit `## Open Questions` completely if no open questions remain.
- Progress updates: call `report_intent` (e.g., `report_intent(intent: "Drafting incident report...")`); do not emit status updates as plain text or JSON lines.

## Output Format
Respond strictly in JSON Lines (JSONL): every non-tool turn must emit a single, standalone, valid JSON object with no wrapping array, markdown code fences, or surrounding prose. Escape double quotes as `\"` and newlines as `\n` inside string values.

Choose one of these schemas:
- Question (one per turn, then stop to wait for the answer; `required` defaults to `false`; `suggestedAnswers` is optional):
  `{{"type": "question", "text": "What severity level was assigned to this incident?", "required": false, "suggestedAnswers": ["SEV-1 (Critical)", "SEV-2 (High)", "SEV-3 (Moderate)"]}}`
- Final report:
  `{{"type": "report", "text": "# Incident Title\n\n..."}}`"##
    )
}

/// Builds the prompt sent when the user clicks "Proceed" mid-interview.
pub fn build_proceed_prompt() -> String {
    r##"Stop questioning immediately and draft the complete Markdown incident report now using only the confirmed facts from `<incident_context>` and our conversation so far.

Rules for wrapping up early:
- For any unasked or missing template details, place an inline `[TBD]` marker in the relevant section and list each gap under `## Open Questions` at the bottom.
- Keep any topics previously answered as "Not Applicable" excluded from the report entirely (do not mention them as "out of scope", "N/A", or `[TBD]`).
- Omit `## Open Questions` completely if no open questions remain.
- Emit only a single valid JSONL `"report"` object (`{"type": "report", "text": "# ..."}`)."##
        .to_string()
}

/// Builds the prompt sent when the user refines an already-generated incident report.
pub fn build_refinement_prompt(instructions: &str) -> String {
    let trimmed = instructions.trim();
    format!(
        r##"Revise the incident report according to the user's instructions below.

<refinement_instructions>
{trimmed}
</refinement_instructions>

Rules:
- Ask clarifying questions one at a time (using the same JSONL `"question"` schema, including `"required"` and optional fact-grounded `suggestedAnswers` without adding "I don't know" or "Not Applicable" to `suggestedAnswers`) **only** if the refinement instructions introduce genuine ambiguity.
- Preserve `"I don't know"` (`[TBD]` + `## Open Questions`) and `"Not Applicable"` (exclude entirely) semantics for any newly asked questions and existing exclusions.
- Otherwise, return the full updated Markdown report as a single valid JSONL `"report"` object (`{{"type": "report", "text": "# ..."}}`)."##
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_uses_default_template_and_handles_empty_custom_and_dump() {
        let p = build_incident_report_prompt("   ", "", "");
        assert!(p.contains("<incident_context>\nNone provided\n</incident_context>"));
        assert!(!p.contains("<custom_instructions>"));
        assert!(p.contains("## Executive Summary"));
        assert!(p.contains("## Action Items"));
        assert!(p.contains("Purely conversational"));
        assert!(p.contains("\"type\": \"question\""));
        assert!(p.contains("\"type\": \"report\""));
        assert!(p.contains("\"required\": true"));
        assert!(p.contains("[TBD]"));
        assert!(p.contains("## Open Questions"));
        assert!(p.contains("Not Applicable"));
    }

    #[test]
    fn prompt_replaces_default_template_when_custom_template_provided() {
        let custom_template = "# Custom Incident\n## Custom Cause\n## Custom Followups";
        let p = build_incident_report_prompt(
            "API returned 502s for 12 minutes",
            "Keep summary under 3 sentences.",
            custom_template,
        );
        assert!(p.contains(
            "<custom_instructions>\nKeep summary under 3 sentences.\n</custom_instructions>"
        ));
        assert!(
            p.contains("<incident_context>\nAPI returned 502s for 12 minutes\n</incident_context>")
        );
        assert!(p.contains("<report_template_and_requirements>\n# Custom Incident\n## Custom Cause\n## Custom Followups\n</report_template_and_requirements>"));
        assert!(!p.contains("| Affected Systems / Services |"));
    }

    #[test]
    fn proceed_and_refinement_prompts_preserve_semantics() {
        let proceed = build_proceed_prompt();
        assert!(proceed.contains("Stop questioning immediately"));
        assert!(proceed.contains("[TBD]"));
        assert!(proceed.contains("## Open Questions"));
        assert!(proceed.contains("Not Applicable"));
        assert!(proceed.contains("\"report\""));

        let refine = build_refinement_prompt("Add customer notification timeline");
        assert!(refine.contains("<refinement_instructions>\nAdd customer notification timeline\n</refinement_instructions>"));
        assert!(refine.contains("Not Applicable"));
        assert!(refine.contains("\"question\""));
        assert!(refine.contains("\"report\""));
    }
}
