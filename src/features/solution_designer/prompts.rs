use crate::features::solution_designer::storage::{DesignArea, LoadedProject, README_FILE_NAME};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AreaDesignMode {
    Initial,
    ResumeActive,
    Redesign,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseSaveTarget<'a> {
    GroundRules,
    ReadmeRefine,
    Area {
        title: &'a str,
        file: &'a str,
    },
    NewArea {
        title: &'a str,
        suggested_file: &'a str,
    },
}

/// 1-based inclusive line range selected in a document for targeted refinement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineSelection {
    pub start_line: usize,
    pub end_line: usize,
}

impl LineSelection {
    /// Creates a normalized 1-based inclusive line range (`start_line >= 1`, `start_line <= end_line`).
    pub fn new(start_line: usize, end_line: usize) -> Option<Self> {
        if start_line == 0 || end_line == 0 {
            return None;
        }
        let (start_line, end_line) = if start_line <= end_line {
            (start_line, end_line)
        } else {
            (end_line, start_line)
        };
        Some(Self {
            start_line,
            end_line,
        })
    }

    /// Formats as `"Line 17"` or `"Lines 23 - 34"`.
    pub fn label(self) -> String {
        if self.start_line == self.end_line {
            format!("Line {}", self.start_line)
        } else {
            format!("Lines {} - {}", self.start_line, self.end_line)
        }
    }

    /// Clamps this selection against a document's total line count, returning `None`
    /// if the document has no lines or `start_line` is past the end.
    pub fn clamp_to_line_count(self, total_lines: usize) -> Option<Self> {
        if total_lines == 0 || self.start_line > total_lines {
            return None;
        }
        Some(Self {
            start_line: self.start_line,
            end_line: self.end_line.min(total_lines),
        })
    }
}

fn target_selection_block(target_file: &str, selected_lines: Option<LineSelection>) -> String {
    let Some(selection) = selected_lines else {
        return String::new();
    };
    let location = selection.label();
    format!(
        "\n<target_selection>\nFile: {target_file}\nLocation: {location} (1-based, inclusive)\nThe user highlighted {location} in `{target_file}`. Use your file tools to inspect those exact 1-based line numbers on disk (do not estimate line numbers from unnumbered text) and focus your refinement on that area unless the instructions below explicitly require broader updates for consistency.\n</target_selection>\n"
    )
}

fn custom_instructions_block(custom_general: &str) -> String {
    let trimmed = custom_general.trim();
    if trimmed.is_empty() {
        String::new()
    } else {
        format!("\n<custom_instructions>\n{trimmed}\n</custom_instructions>\n")
    }
}

fn format_areas_overview(project: &LoadedProject) -> String {
    if project.metadata.areas.is_empty() {
        return "None defined yet.".to_string();
    }
    project
        .metadata
        .areas
        .iter()
        .map(|area| {
            let summary = if area.summary.trim().is_empty() {
                "No summary yet".to_string()
            } else {
                area.summary.trim().to_string()
            };
            format!(
                "- **{}** (`{}`) [{}] — {}",
                area.title,
                area.file,
                area.status.label(),
                summary
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

const SHARED_WORKSPACE_AND_FORMAT_RULES: &str = r##"## Context & Interview Mechanics
- Purely greenfield / freeform context: base your questions and design on the user's context, your existing project markdown files, and your conversation — do not assume or reference any external codebase or issue tracker.
- Ask **one question per turn**, then stop and wait for the user's answer.
- For each question, proactively recommend an option with concise rationale, and provide clickable `suggestedAnswers` (putting your recommended option first, prefixed with `(Recommended)`).
- If the user asks you to proceed with what you know, wrap up immediately using reasonable recommendations and note any unconfirmed choices under `## Risks & Open Questions`.
- If the user asks to **pause and save progress** for later, do **NOT** invent or guess unasked decisions — write only what has been discussed/decided so far plus a `## Remaining Interview Topics` section to disk, and emit a `"paused"` JSONL object.

## Workspace & File Rules
- Your working directory is the project's documentation folder. Use your file tools to read and write Markdown files directly in this directory.
- **NEVER create, edit, or delete `.stitch.json`** — Stitch manages `.stitch.json` automatically from your completion message.
- The user may edit Markdown files directly between turns. Always reload/read the current version of a target file from disk before asking questions or making edits, and preserve the user's manual edits unless asked to change them.
- Progress updates: call `report_intent` (e.g., `report_intent(intent: "Writing 01-system-architecture.md...")`); do not emit status updates as plain text.

## Output Format
Respond strictly in JSON Lines (JSONL): every non-tool turn must emit a single, standalone, valid JSON object with no wrapping array, markdown code fences, or surrounding prose. Escape double quotes as `\"` and newlines as `\n` inside string values."##;

const AREA_DESIGN_INTERVIEW_RULES: &str = r##"## Design Focus & Interview Style
- Stay high-level and solution-oriented: focus on architecture, system boundaries, key decisions & trade-offs, interfaces/contracts, data/control flows (use Mermaid diagrams where helpful), and risks/open questions.
- Use an opinionated `/grill-me` interview style: walk down each branch of the design tree, resolving dependencies between decisions before moving on."##;

/// Builds the Ground Rules interview prompt for a newly created project (or resumes a paused one).
pub fn build_ground_rules_prompt(
    project_name: &str,
    initial_context: &str,
    custom_general: &str,
    is_resume: bool,
) -> String {
    let custom_block = custom_instructions_block(custom_general);
    let context_str = {
        let trimmed = initial_context.trim();
        if trimmed.is_empty() {
            "None provided".to_string()
        } else {
            trimmed.to_string()
        }
    };
    let resume_block = if is_resume {
        format!(
            "\n## Resuming a Paused Ground Rules Session\n- A previous Ground Rules interview was paused early and saved an active draft in `{README_FILE_NAME}` (and possibly initial stub files).\n- **Read `{README_FILE_NAME}` and check existing `.md` files in the directory first** (preserving any manual edits the user made since pausing).\n- Treat already-documented decisions as established and **do NOT re-ask questions already answered in `{README_FILE_NAME}`**. Focus your remaining questions on `## Remaining Interview Topics` and unresolved scope/area breakdown.\n- Once complete, remove the temporary `## Remaining Interview Topics` section from `{README_FILE_NAME}`, write any missing area stub `.md` files, and emit `\"complete\"`.\n"
        )
    } else {
        String::new()
    };

    format!(
        r##"Lead a Ground Rules scoping session for a new project and scaffold its initial documentation files.
{custom_block}
<project>
Name: {project_name}
</project>

<initial_working_context>
{context_str}
</initial_working_context>

{SHARED_WORKSPACE_AND_FORMAT_RULES}
{resume_block}
## Ground Rules Scope & Guardrails
- **Purpose of this phase**: Establish the framing, shared ground rules, and the **list of design stages/areas** to dig into during later sessions.
- **Stay out of the weeds**: Do **NOT** ask about technology choices, schemas, APIs, deployment topology, SLOs, or implementation details in this phase. Whenever a deeper technical question or decision surfaces, defer it by adding it as a bullet point under "Key Topics & Questions to Resolve" inside the relevant area's stub file.
- **Keep it concise**: Aim for roughly 3–6 high-level scoping questions total:
  1. Clarify the core problem, boundaries/non-goals, and any overarching ground rules or constraints (only what is still unclear from `<initial_working_context>`).
  2. Propose a clear breakdown of solution design **areas/stages** (each becoming its own Markdown file) and confirm with the user what to add, split, combine, or drop.
- Once the ground rules and area list are agreed, use your file tools to write:
  - `{README_FILE_NAME}` containing Project Overview, Goals & Non-Goals, Ground Rules & Shared Principles, and a Section Index linking to each area `.md` file.
  - An initial stub `.md` file for every planned area (using numbered kebab-case filenames like `01-system-architecture.md`, `02-data-model.md`, etc.), each with `# <Area Title>`, a short scope summary, and a bulleted list of key topics & questions to resolve in its dedicated session.
- In your `"complete"` JSONL object (and `"paused"`, if enough project context has been established), include a concise `"projectSummary"` field: 1 short plain-text sentence (~10–25 words, no Markdown) summarizing the core goal/purpose of the project for display in Stitch's project list view.
- Only **after** `{README_FILE_NAME}` and all area stub files are written to disk, emit the `"complete"` JSONL object.

Choose one of these JSONL schemas:
- Question (one per turn, then stop to wait for the answer; `suggestedAnswers` is optional):
  `{{"type": "question", "text": "Based on your context, I recommend splitting this into 4 design areas: 1) System Architecture & Boundaries, 2) Core Data & State Model, 3) External Integrations, and 4) Operations & Reliability. Should we keep this breakdown or adjust any areas?", "suggestedAnswers": ["(Recommended) Keep these 4 areas", "Merge Integrations into System Architecture", "Add a Security & Access area"]}}`
- Paused (emit only if the user asked to pause/save early, after writing `{README_FILE_NAME}`):
  `{{"type": "paused", "file": "{README_FILE_NAME}", "summary": "Saved active ground rules draft with remaining topics.", "projectSummary": "Multi-tenant billing platform for real-time usage metering, invoicing, and payment reconciliation.", "areas": []}}`
- Complete (emit only after writing `{README_FILE_NAME}` and stub `.md` files):
  `{{"type": "complete", "summary": "Established ground rules and 4 initial design areas.", "projectSummary": "Multi-tenant billing platform for real-time usage metering, invoicing, and payment reconciliation.", "areas": [{{"id": "system-architecture", "title": "System Architecture", "file": "01-system-architecture.md", "summary": "High-level components, boundaries, and responsibilities"}}]}}`"##
    )
}

/// Builds the `/grill-me` prompt for designing, resuming, or re-designing a specific area.
pub fn build_area_design_prompt(
    project: &LoadedProject,
    area: &DesignArea,
    extra_context: &str,
    custom_general: &str,
    mode: AreaDesignMode,
) -> String {
    let custom_block = custom_instructions_block(custom_general);
    let areas_overview = format_areas_overview(project);
    let extra_str = {
        let trimmed = extra_context.trim();
        if trimmed.is_empty() {
            "None provided".to_string()
        } else {
            trimmed.to_string()
        }
    };
    let area_file = &area.file;
    let mode_note = match mode {
        AreaDesignMode::Initial => {
            "Read the existing stub file (if present) and flesh it out into a complete high-level solution design document.".to_string()
        }
        AreaDesignMode::ResumeActive => format!(
            "This area has an **active in-progress draft** on disk from a paused interview session. Read `{area_file}` carefully first (preserving any manual edits the user made since pausing). Treat already-documented decisions as established and **do NOT re-ask questions already answered in the draft**; focus your `/grill-me` interview on `## Remaining Interview Topics`, `## Risks & Open Questions`, and remaining unexplored architectural branches. Once complete, update `{area_file}` into a cohesive design document (removing the temporary `## Remaining Interview Topics` section) and emit `\"complete\"`."
        ),
        AreaDesignMode::Redesign => {
            "This area already has a draft on disk; read it first, challenge existing assumptions where needed, and rewrite/update the file with the newly agreed design.".to_string()
        }
    };

    format!(
        r##"Lead a focused solution design interview for the **{area_title}** area of **{project_name}**, then write the finalized high-level design document to `{area_file}`.
{custom_block}
<project>
Name: {project_name}
Initial Context: {initial_context}
</project>

<target_area>
ID: {area_id}
Title: {area_title}
File: {area_file}
Summary: {area_summary}
</target_area>

<additional_area_context>
{extra_str}
</additional_area_context>

<existing_project_areas>
{areas_overview}
</existing_project_areas>

{AREA_DESIGN_INTERVIEW_RULES}

{SHARED_WORKSPACE_AND_FORMAT_RULES}

## Area Design Process & Scope Guardrails
1. First, read `{README_FILE_NAME}`, `{area_file}` (if it exists), and any relevant drafted sibling area `.md` files so your questions and design stay consistent with the project's ground rules.
2. {mode_note}
3. Conduct a `/grill-me` interview one question at a time until all key architectural decisions, interfaces, trade-offs, and failure modes for **{area_title}** are resolved.
4. Write the design to `{area_file}` using flexible high-level sections adapted to the topic (typically: `## Overview`, `## Key Decisions & Trade-offs`, `## Architecture & Flow` with Mermaid diagrams where helpful, `## Interfaces & Boundaries`, `## Risks & Open Questions`).
5. **Scope guardrail**: Keep your edits focused on `{area_file}` (and optionally update `{README_FILE_NAME}`'s section index/status if needed). **Never modify sibling area `.md` files**; if this design has cross-cutting impacts on other areas, list them under a `## Cross-Cutting Notes` or `## Risks & Open Questions` section in `{area_file}`.
6. Only **after** `{area_file}` is written on disk, emit the `"complete"` JSONL object.

Choose one of these JSONL schemas:
- Question (one per turn, then stop to wait for the answer):
  `{{"type": "question", "text": "...", "suggestedAnswers": ["(Recommended) ...", "..."]}}`
- Paused (emit only if the user asked to pause/save early, after writing `{area_file}`):
  `{{"type": "paused", "file": "{area_file}", "summary": "Saved active design draft with remaining interview topics."}}`
- Complete (emit only after writing `{area_file}`):
  `{{"type": "complete", "file": "{area_file}", "summary": "Concise 1-sentence summary of what was designed in this area."}}"##,
        area_title = area.title,
        area_file = area.file,
        area_id = area.id,
        area_summary = if area.summary.trim().is_empty() {
            "N/A"
        } else {
            area.summary.trim()
        },
        project_name = project.metadata.name,
        initial_context = if project.metadata.initial_context.trim().is_empty() {
            "None provided"
        } else {
            project.metadata.initial_context.trim()
        },
    )
}

/// Builds the `/grill-me` prompt for adding and designing a brand-new area inside an existing project.
pub fn build_new_area_prompt(
    project: &LoadedProject,
    title: &str,
    suggested_file: &str,
    extra_context: &str,
    custom_general: &str,
) -> String {
    let custom_block = custom_instructions_block(custom_general);
    let areas_overview = format_areas_overview(project);
    let extra_str = {
        let trimmed = extra_context.trim();
        if trimmed.is_empty() {
            "None provided".to_string()
        } else {
            trimmed.to_string()
        }
    };

    format!(
        r##"Lead a focused solution design interview for a **new design area** titled **{title}** in **{project_name}**, then write its high-level design document to `{suggested_file}`.
{custom_block}
<project>
Name: {project_name}
Initial Context: {initial_context}
</project>

<new_area>
Title: {title}
Target File: {suggested_file}
</new_area>

<additional_area_context>
{extra_str}
</additional_area_context>

<existing_project_areas>
{areas_overview}
</existing_project_areas>

{AREA_DESIGN_INTERVIEW_RULES}

{SHARED_WORKSPACE_AND_FORMAT_RULES}

## New Area Process & Scope Guardrails
1. Read `{README_FILE_NAME}` and any relevant drafted sibling `.md` files first to align with existing ground rules and boundaries.
2. Run a `/grill-me` interview one question at a time to resolve the design of **{title}**.
3. Write the high-level design document to `{suggested_file}` (Overview, Key Decisions & Trade-offs, Architecture & Flow with Mermaid where helpful, Interfaces & Boundaries, Risks & Open Questions).
4. Add **{title}** (`{suggested_file}`) to the Section Index in `{README_FILE_NAME}` if `{README_FILE_NAME}` exists. **Never modify sibling area `.md` files**; surface any cross-cutting impacts as notes in `{suggested_file}`.
5. Only **after** `{suggested_file}` is written on disk, emit the `"complete"` JSONL object.

Choose one of these JSONL schemas:
- Question (one per turn, then stop to wait for the answer):
  `{{"type": "question", "text": "...", "suggestedAnswers": ["(Recommended) ...", "..."]}}`
- Paused (emit only if the user asked to pause/save early, after writing `{suggested_file}`):
  `{{"type": "paused", "file": "{suggested_file}", "summary": "Saved active design draft with remaining interview topics."}}`
- Complete (emit only after writing `{suggested_file}`):
  `{{"type": "complete", "file": "{suggested_file}", "summary": "Concise 1-sentence summary of this new area."}}"##,
        project_name = project.metadata.name,
        initial_context = if project.metadata.initial_context.trim().is_empty() {
            "None provided"
        } else {
            project.metadata.initial_context.trim()
        },
    )
}

/// Builds a standalone refinement prompt when no live in-memory Copilot session exists for the target document.
pub fn build_standalone_refinement_prompt(
    project: &LoadedProject,
    target_title: &str,
    target_file: &str,
    is_readme: bool,
    instructions: &str,
    custom_general: &str,
    selected_lines: Option<LineSelection>,
) -> String {
    let custom_block = custom_instructions_block(custom_general);
    let areas_overview = format_areas_overview(project);
    let selection_block = target_selection_block(target_file, selected_lines);

    let readme_rule = if is_readme {
        "If the refinement adds new design areas, also create initial stub `.md` files for them and include the full updated `areas` array in your `\"complete\"` message. Include an updated concise plain-text `\"projectSummary\"` (1 short sentence, ~10–25 words, no Markdown) in `\"complete\"` if the project's core goals changed or no summary exists yet. Do not modify existing drafted/finalized area `.md` files.".to_string()
    } else {
        format!(
            "Modify only `{target_file}` (and optionally update `{README_FILE_NAME}`'s index/summary if needed). **Never modify sibling area `.md` files**; note any cross-cutting impacts inside `{target_file}`."
        )
    };

    let paused_schema = if is_readme {
        format!(
            r#"`{{"type": "paused", "file": "{README_FILE_NAME}", "summary": "Saved active ground rules draft with remaining topics.", "projectSummary": "Concise 1-sentence plain-text summary of the project's core goal (if established/updated).", "areas": []}}`"#
        )
    } else {
        format!(
            r#"`{{"type": "paused", "file": "{target_file}", "summary": "Saved active draft with remaining interview topics."}}`"#
        )
    };

    let complete_schema = if is_readme {
        format!(
            r#"`{{"type": "complete", "file": "{README_FILE_NAME}", "summary": "Updated ground rules.", "projectSummary": "Concise 1-sentence plain-text summary of the project's core goal (if updated or missing).", "areas": [{{"id": "...", "title": "...", "file": "01-....md", "summary": "..."}}]}}`"#
        )
    } else {
        format!(
            r#"`{{"type": "complete", "file": "{target_file}", "summary": "Concise summary of the updated design."}}`"#
        )
    };

    let project_summary_line = if is_readme {
        let current = project.metadata.summary.trim();
        let display = if current.is_empty() {
            "None yet"
        } else {
            current
        };
        format!("\nCurrent Summary: {display}")
    } else {
        String::new()
    };

    format!(
        r##"Refine the existing solution design document `{target_file}` ({target_title}) for **{project_name}** according to the user's instructions.
{custom_block}
<project>
Name: {project_name}{project_summary_line}
</project>

<existing_project_areas>
{areas_overview}
</existing_project_areas>
{selection_block}
<refinement_instructions>
{instructions}
</refinement_instructions>

{AREA_DESIGN_INTERVIEW_RULES}

{SHARED_WORKSPACE_AND_FORMAT_RULES}

## Refinement Process
1. First, reload and read the current version of `{target_file}` and `{README_FILE_NAME}` directly from disk (the user may have edited them manually; treat the on-disk content as authoritative and preserve manual edits unless the refinement instructions ask to change them), plus relevant sibling docs if context is needed.
2. Ask clarifying questions one at a time **only** if the refinement instructions introduce genuine ambiguity; otherwise apply the changes directly to `{target_file}`.
3. {readme_rule}
4. Only **after** the updated file(s) are saved on disk, emit the `"complete"` JSONL object.

Choose one of these JSONL schemas:
- Question (one per turn, then stop to wait for the answer):
  `{{"type": "question", "text": "...", "suggestedAnswers": ["(Recommended) ...", "..."]}}`
- Paused (emit only if the user asked to pause/save early, after writing `{target_file}`):
  {paused_schema}
- Complete (emit only after writing `{target_file}`):
  {complete_schema}"##,
        project_name = project.metadata.name,
    )
}

const MAX_INLINE_DOC_BYTES: usize = 64 * 1024;

/// Builds a refinement prompt for a live in-memory Copilot session, instructing it to reload the
/// current document from disk and embedding the latest content when the user edited it since the
/// agent's last turn.
pub fn build_live_refinement_prompt(
    target_file: &str,
    instructions: &str,
    current_content: Option<&str>,
    edited_since_last_turn: bool,
    selected_lines: Option<LineSelection>,
) -> String {
    let edited_notice = if edited_since_last_turn {
        format!(
            "IMPORTANT: `{target_file}` has been edited on disk since your last turn. Do NOT rely on earlier versions of `{target_file}` from conversation history.\n\n"
        )
    } else {
        String::new()
    };

    let inline_doc = if edited_since_last_turn {
        match current_content {
            Some(doc) if !doc.is_empty() && doc.len() <= MAX_INLINE_DOC_BYTES => {
                format!("\n<current_document file=\"{target_file}\">\n{doc}\n</current_document>\n")
            }
            _ => String::new(),
        }
    } else {
        String::new()
    };

    let selection_block = target_selection_block(target_file, selected_lines);
    let readme_summary_note = if target_file.eq_ignore_ascii_case(README_FILE_NAME) {
        " If the project's core goals changed (or no project summary was set yet), also include an updated concise 1-sentence plain-text `\"projectSummary\"` (~10–25 words, no Markdown) in your `\"complete\"` JSONL message."
    } else {
        ""
    };

    format!(
        r##"{edited_notice}First, reload/read the current version of `{target_file}` from disk using your file tools before asking clarifying questions or applying edits. Preserve any manual edits the user made unless the refinement instructions below ask to change them.{inline_doc}{selection_block}
Refine `{target_file}` according to these instructions (ask clarifying questions one at a time only if genuinely ambiguous, otherwise edit `{target_file}` on disk and emit a "complete" JSONL message):{readme_summary_note}
{instructions}"##
    )
}

/// Builds a wrap-up prompt when the user clicks "Save & Pause" mid-interview.
pub fn build_pause_and_save_prompt(
    target: PauseSaveTarget<'_>,
    extra_note: Option<&str>,
) -> String {
    let extra_note_block = match extra_note.map(str::trim).filter(|s| !s.is_empty()) {
        Some(note) => format!(
            "\n<additional_user_note>\nThe user also included this note when pausing:\n{note}\nIncorporate this note into the saved draft before finalizing.\n</additional_user_note>\n"
        ),
        None => String::new(),
    };

    let (target_file, target_rules, paused_schema) = match target {
        PauseSaveTarget::GroundRules => (
            README_FILE_NAME.to_string(),
            format!(
                "- Write/update `{README_FILE_NAME}` with the project overview, goals/non-goals, ground rules, and any tentative design areas discussed so far.\n- Only create initial area stub `.md` files if the area breakdown was already agreed; otherwise leave stub creation for when the Ground Rules interview resumes.\n- Include any created/agreed areas in `areas`, or `\"areas\": []` if the area list is not yet finalized.\n- Include `\"projectSummary\"` (1 short plain-text sentence, ~10–25 words, no Markdown) summarizing the project's core goal based on what has been discussed so far, or omit it if not yet established."
            ),
            format!(
                r#"`{{"type": "paused", "file": "{README_FILE_NAME}", "summary": "Saved active ground rules draft with remaining topics.", "projectSummary": "Concise 1-sentence plain-text summary of the project's core goal (if established).", "areas": []}}`"#
            ),
        ),
        PauseSaveTarget::ReadmeRefine => (
            README_FILE_NAME.to_string(),
            format!(
                "- Update `{README_FILE_NAME}` with the refinement progress and decisions agreed so far.\n- Do not modify existing drafted/finalized area `.md` files.\n- Include `\"areas\": []` (or the updated area list if new areas were already created).\n- Include an updated `\"projectSummary\"` (1 short plain-text sentence, ~10–25 words, no Markdown) if the project's core goals changed; otherwise omit it."
            ),
            format!(
                r#"`{{"type": "paused", "file": "{README_FILE_NAME}", "summary": "Saved active ground rules draft with remaining topics.", "projectSummary": "Concise 1-sentence plain-text summary (if updated).", "areas": []}}`"#
            ),
        ),
        PauseSaveTarget::Area { title, file } => (
            file.to_string(),
            format!(
                "- Update `{file}` ({title}) with everything decided and discussed so far.\n- **Never modify sibling area `.md` files**."
            ),
            format!(
                r#"`{{"type": "paused", "file": "{file}", "summary": "Saved active draft for {title} with remaining interview topics."}}`"#
            ),
        ),
        PauseSaveTarget::NewArea {
            title,
            suggested_file,
        } => (
            suggested_file.to_string(),
            format!(
                "- Write `{suggested_file}` ({title}) with everything decided and discussed so far.\n- **Never modify sibling area `.md` files**."
            ),
            format!(
                r#"`{{"type": "paused", "file": "{suggested_file}", "summary": "Saved active draft for {title} with remaining interview topics."}}`"#
            ),
        ),
    };

    format!(
        r##"The user wants to **pause this interview session and save progress** so they can resume later.
{extra_note_block}
## Instructions for Saving & Pausing
1. **Do NOT ask any further questions** and **do NOT invent or guess** architectural decisions for topics we haven't resolved yet.
2. First reload/read `{target_file}` from disk (if it exists) so you preserve any prior content or manual user edits.
3. Write an updated **in-progress draft** to `{target_file}` capturing all decisions, rationale, boundaries, and diagrams discussed so far.
4. Include a `## Remaining Interview Topics` section at the bottom listing the unanswered question(s) and unexplored design branches to pick up next time.
5. {target_rules}
6. **NEVER create, edit, or delete `.stitch.json`**.
7. Only **after** `{target_file}` is written to disk, emit a single standalone JSONL object:
   {paused_schema}"##
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::solution_designer::storage::{
        AreaStatus, DesignProjectMetadata, GroundRulesStatus,
    };
    use std::path::PathBuf;

    fn sample_project() -> LoadedProject {
        LoadedProject {
            dir: PathBuf::from("/tmp/demo-project"),
            metadata: DesignProjectMetadata {
                version: 1,
                name: "Demo Platform".to_string(),
                slug: "demo-platform".to_string(),
                initial_context: "Event-driven billing".to_string(),
                summary: String::new(),
                ground_rules_completed: true,
                ground_rules_status: Some(GroundRulesStatus::Completed),
                created_at: "2026-01-01T00:00:00Z".to_string(),
                updated_at: "2026-01-01T00:00:00Z".to_string(),
                areas: vec![DesignArea {
                    id: "ingestion".to_string(),
                    title: "Event Ingestion".to_string(),
                    file: "01-event-ingestion.md".to_string(),
                    summary: "Webhook and queue intake".to_string(),
                    status: AreaStatus::Planned,
                    created_at: "2026-01-01T00:00:00Z".to_string(),
                    updated_at: "2026-01-01T00:00:00Z".to_string(),
                }],
            },
        }
    }

    #[test]
    fn ground_rules_prompt_includes_context_custom_instructions_and_stitch_json_guardrail() {
        let p = build_ground_rules_prompt(
            "Billing",
            "Multi-tenant SaaS",
            "Keep diagrams simple.",
            false,
        );
        assert!(p.contains("Name: Billing"));
        assert!(p.contains("Multi-tenant SaaS"));
        assert!(p.contains("<custom_instructions>\nKeep diagrams simple.\n</custom_instructions>"));
        assert!(p.contains("NEVER create, edit, or delete `.stitch.json`"));
        assert!(p.contains("Stay out of the weeds"));
        assert!(p.contains("Do **NOT** ask about technology choices"));
        assert!(!p.contains("active-active"));
        assert!(!p.contains("Resuming a Paused Ground Rules Session"));
        assert!(p.contains("\"type\": \"question\""));
        assert!(p.contains("\"type\": \"paused\""));
        assert!(p.contains("\"type\": \"complete\""));
        assert!(p.contains("\"projectSummary\""));

        let resumed = build_ground_rules_prompt("Billing", "Multi-tenant SaaS", "", true);
        assert!(resumed.contains("Resuming a Paused Ground Rules Session"));
        assert!(resumed.contains("do NOT re-ask questions already answered"));
        assert!(resumed.contains("## Remaining Interview Topics"));
        assert!(resumed.contains("\"projectSummary\""));
    }

    #[test]
    fn area_design_prompt_includes_target_area_and_sibling_guardrail() {
        let proj = sample_project();
        let area = proj.metadata.areas[0].clone();
        let p = build_area_design_prompt(
            &proj,
            &area,
            "Focus on idempotency",
            "",
            AreaDesignMode::Initial,
        );
        assert!(p.contains("01-event-ingestion.md"));
        assert!(p.contains("Focus on idempotency"));
        assert!(p.contains("Never modify sibling area `.md` files"));
        assert!(p.contains("\"type\": \"paused\""));

        let resumed = build_area_design_prompt(&proj, &area, "", "", AreaDesignMode::ResumeActive);
        assert!(resumed.contains("active in-progress draft"));
        assert!(resumed.contains("do NOT re-ask questions already answered in the draft"));
        assert!(resumed.contains("## Remaining Interview Topics"));
    }

    #[test]
    fn new_area_and_standalone_refinement_prompts_include_target_files() {
        let proj = sample_project();
        let new_p = build_new_area_prompt(&proj, "Reporting", "02-reporting.md", "", "");
        assert!(new_p.contains("Target File: 02-reporting.md"));

        let ref_p = build_standalone_refinement_prompt(
            &proj,
            "Event Ingestion",
            "01-event-ingestion.md",
            false,
            "Add dead-letter queue retry policy",
            "",
            None,
        );
        assert!(ref_p.contains("01-event-ingestion.md"));
        assert!(ref_p.contains("Add dead-letter queue retry policy"));
        assert!(!ref_p.contains("<target_selection>"));
    }

    #[test]
    fn live_refinement_prompt_instructs_reload_and_embeds_changed_doc() {
        let unchanged = build_live_refinement_prompt(
            "01-event-ingestion.md",
            "Clarify batching",
            Some("# Event Ingestion\nOld"),
            false,
            None,
        );
        assert!(
            unchanged
                .contains("reload/read the current version of `01-event-ingestion.md` from disk")
        );
        assert!(!unchanged.contains("IMPORTANT:"));
        assert!(!unchanged.contains("<current_document"));
        assert!(!unchanged.contains("<target_selection>"));

        let changed_small = build_live_refinement_prompt(
            "01-event-ingestion.md",
            "Clarify batching",
            Some("# Event Ingestion\nUser edited section"),
            true,
            None,
        );
        assert!(
            changed_small.contains("IMPORTANT: `01-event-ingestion.md` has been edited on disk")
        );
        assert!(changed_small.contains("<current_document file=\"01-event-ingestion.md\">"));
        assert!(changed_small.contains("User edited section"));

        let oversized = "a".repeat(MAX_INLINE_DOC_BYTES + 1);
        let changed_large = build_live_refinement_prompt(
            "01-event-ingestion.md",
            "Clarify batching",
            Some(&oversized),
            true,
            None,
        );
        assert!(
            changed_large.contains("IMPORTANT: `01-event-ingestion.md` has been edited on disk")
        );
        assert!(
            changed_large
                .contains("reload/read the current version of `01-event-ingestion.md` from disk")
        );
        assert!(!changed_large.contains("<current_document"));
    }

    #[test]
    fn line_selection_normalizes_formats_and_clamps() {
        assert_eq!(LineSelection::new(0, 5), None);
        assert_eq!(LineSelection::new(5, 0), None);

        let single = LineSelection::new(17, 17).expect("single line");
        assert_eq!(single.start_line, 17);
        assert_eq!(single.end_line, 17);
        assert_eq!(single.label(), "Line 17");

        let range = LineSelection::new(34, 23).expect("reversed range");
        assert_eq!(range.start_line, 23);
        assert_eq!(range.end_line, 34);
        assert_eq!(range.label(), "Lines 23 - 34");

        assert_eq!(range.clamp_to_line_count(0), None);
        assert_eq!(range.clamp_to_line_count(22), None);
        assert_eq!(range.clamp_to_line_count(30), LineSelection::new(23, 30));
        assert_eq!(range.clamp_to_line_count(50), LineSelection::new(23, 34));
    }

    #[test]
    fn refinement_prompts_include_target_selection_when_provided() {
        let proj = sample_project();
        let single = LineSelection::new(17, 17);
        let range = LineSelection::new(23, 34);

        let standalone = build_standalone_refinement_prompt(
            &proj,
            "Event Ingestion",
            "01-event-ingestion.md",
            false,
            "Fix wording",
            "",
            single,
        );
        assert!(standalone.contains("<target_selection>"));
        assert!(standalone.contains("File: 01-event-ingestion.md"));
        assert!(standalone.contains("Location: Line 17 (1-based, inclusive)"));
        assert!(standalone.contains("inspect those exact 1-based line numbers on disk"));

        let live_unchanged = build_live_refinement_prompt(
            "01-event-ingestion.md",
            "Rewrite this section",
            None,
            false,
            range,
        );
        assert!(live_unchanged.contains("<target_selection>"));
        assert!(live_unchanged.contains("Location: Lines 23 - 34 (1-based, inclusive)"));

        let live_changed = build_live_refinement_prompt(
            "01-event-ingestion.md",
            "Rewrite this section",
            Some("# Event Ingestion\nLine 2"),
            true,
            range,
        );
        assert!(live_changed.contains("<current_document file=\"01-event-ingestion.md\">"));
        assert!(live_changed.contains("<target_selection>"));
        assert!(live_changed.contains("do not estimate line numbers from unnumbered text"));
    }

    #[test]
    fn pause_and_save_prompt_covers_all_targets_and_optional_note() {
        let gr = build_pause_and_save_prompt(PauseSaveTarget::GroundRules, None);
        assert!(gr.contains("README.md"));
        assert!(gr.contains("Do NOT ask any further questions"));
        assert!(gr.contains("do **NOT** invent or guess") || gr.contains("do NOT invent or guess"));
        assert!(gr.contains("## Remaining Interview Topics"));
        assert!(gr.contains("\"type\": \"paused\""));
        assert!(!gr.contains("<additional_user_note>"));

        let readme_refine =
            build_pause_and_save_prompt(PauseSaveTarget::ReadmeRefine, Some("Keep 3 areas"));
        assert!(readme_refine.contains("README.md"));
        assert!(readme_refine.contains("<additional_user_note>"));
        assert!(readme_refine.contains("Keep 3 areas"));

        let area = build_pause_and_save_prompt(
            PauseSaveTarget::Area {
                title: "Event Ingestion",
                file: "01-event-ingestion.md",
            },
            Some("  "),
        );
        assert!(area.contains("01-event-ingestion.md"));
        assert!(area.contains("Event Ingestion"));
        assert!(!area.contains("<additional_user_note>"));

        let new_area = build_pause_and_save_prompt(
            PauseSaveTarget::NewArea {
                title: "Billing",
                suggested_file: "02-billing.md",
            },
            None,
        );
        assert!(new_area.contains("02-billing.md"));
        assert!(new_area.contains("Billing"));
        assert!(new_area.contains("Never modify sibling area `.md` files"));
    }

    #[test]
    fn project_summary_guidance_is_scoped_to_ground_rules_and_readme_prompts() {
        let proj = sample_project();

        let gr_pause = build_pause_and_save_prompt(PauseSaveTarget::GroundRules, None);
        assert!(gr_pause.contains("\"projectSummary\""));

        let readme_pause = build_pause_and_save_prompt(PauseSaveTarget::ReadmeRefine, None);
        assert!(readme_pause.contains("\"projectSummary\""));

        let area_pause = build_pause_and_save_prompt(
            PauseSaveTarget::Area {
                title: "Event Ingestion",
                file: "01-event-ingestion.md",
            },
            None,
        );
        assert!(!area_pause.contains("projectSummary"));

        let readme_standalone = build_standalone_refinement_prompt(
            &proj,
            "Overview & Ground Rules",
            "README.md",
            true,
            "Clarify goals",
            "",
            None,
        );
        assert!(readme_standalone.contains("Current Summary: None yet"));
        assert!(readme_standalone.contains("\"projectSummary\""));

        let area_standalone = build_standalone_refinement_prompt(
            &proj,
            "Event Ingestion",
            "01-event-ingestion.md",
            false,
            "Clarify retries",
            "",
            None,
        );
        assert!(!area_standalone.contains("projectSummary"));

        let readme_live =
            build_live_refinement_prompt("README.md", "Update goals", None, false, None);
        assert!(readme_live.contains("\"projectSummary\""));

        let area_live = build_live_refinement_prompt(
            "01-event-ingestion.md",
            "Update retries",
            None,
            false,
            None,
        );
        assert!(!area_live.contains("projectSummary"));

        let area_design = build_area_design_prompt(
            &proj,
            &proj.metadata.areas[0],
            "",
            "",
            AreaDesignMode::Initial,
        );
        assert!(!area_design.contains("projectSummary"));

        let new_area = build_new_area_prompt(&proj, "Reporting", "02-reporting.md", "", "");
        assert!(!new_area.contains("projectSummary"));
    }
}
