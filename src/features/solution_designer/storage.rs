use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use anyhow::Context as _;
use serde::{Deserialize, Serialize};

pub const METADATA_FILE_NAME: &str = ".stitch.json";
pub const README_FILE_NAME: &str = "README.md";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AreaStatus {
    #[default]
    Planned,
    Active,
    Drafted,
    Finalized,
}

impl AreaStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Planned => "Planned",
            Self::Active => "Active",
            Self::Drafted => "Drafted",
            Self::Finalized => "Finalized",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GroundRulesStatus {
    #[default]
    Pending,
    Active,
    Completed,
}

impl GroundRulesStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "Pending",
            Self::Active => "Active",
            Self::Completed => "Ready",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DesignArea {
    pub id: String,
    pub title: String,
    pub file: String,
    pub summary: String,
    pub status: AreaStatus,
    pub created_at: String,
    pub updated_at: String,
}

impl Default for DesignArea {
    fn default() -> Self {
        let now = now_rfc3339();
        Self {
            id: String::new(),
            title: String::new(),
            file: String::new(),
            summary: String::new(),
            status: AreaStatus::Planned,
            created_at: now.clone(),
            updated_at: now,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DesignProjectMetadata {
    pub version: u32,
    pub name: String,
    pub slug: String,
    pub initial_context: String,
    pub summary: String,
    pub ground_rules_completed: bool,
    #[serde(default)]
    pub ground_rules_status: Option<GroundRulesStatus>,
    pub created_at: String,
    pub updated_at: String,
    pub areas: Vec<DesignArea>,
}

fn normalize_single_line(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl DesignProjectMetadata {
    pub fn effective_ground_rules_status(&self) -> GroundRulesStatus {
        if let Some(status) = self.ground_rules_status {
            status
        } else if self.ground_rules_completed {
            GroundRulesStatus::Completed
        } else {
            GroundRulesStatus::Pending
        }
    }

    pub fn set_ground_rules_status(&mut self, status: GroundRulesStatus) {
        self.ground_rules_status = Some(status);
        self.ground_rules_completed = status == GroundRulesStatus::Completed;
    }

    /// Returns a single-line summary for the project list view, preferring the
    /// agent-generated `summary` and falling back to normalized `initial_context`.
    pub fn list_summary(&self) -> Option<String> {
        let summary = normalize_single_line(&self.summary);
        if !summary.is_empty() {
            return Some(summary);
        }
        let fallback = normalize_single_line(&self.initial_context);
        if !fallback.is_empty() {
            Some(fallback)
        } else {
            None
        }
    }
}

impl Default for DesignProjectMetadata {
    fn default() -> Self {
        let now = now_rfc3339();
        Self {
            version: 1,
            name: String::new(),
            slug: String::new(),
            initial_context: String::new(),
            summary: String::new(),
            ground_rules_completed: false,
            ground_rules_status: None,
            created_at: now.clone(),
            updated_at: now,
            areas: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedProject {
    pub dir: PathBuf,
    pub metadata: DesignProjectMetadata,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportedArea {
    #[serde(default)]
    pub id: Option<String>,
    pub title: String,
    #[serde(default)]
    pub file: String,
    #[serde(default)]
    pub summary: String,
}

fn now_rfc3339() -> String {
    chrono::Utc::now().to_rfc3339()
}

/// Converts arbitrary text into a lowercase ASCII slug capped at 60 characters.
pub fn slugify(input: &str, fallback: &str) -> String {
    let mut slug = String::new();
    for c in input.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    let trimmed = slug.trim_matches('-');
    let capped: String = trimmed.chars().take(60).collect();
    let final_slug = capped.trim_matches('-');
    if final_slug.is_empty() {
        fallback.to_string()
    } else {
        final_slug.to_string()
    }
}

/// Sanitizes an area markdown filename so it is always a single normal relative `.md` file
/// and never `.stitch.json` or `README.md`.
pub fn sanitize_relative_md_file(raw: &str, fallback_title: &str) -> String {
    let normalized = raw.trim().replace('\\', "/");
    let candidate = Path::new(&normalized)
        .components()
        .rfind(|c| matches!(c, Component::Normal(_)))
        .and_then(|c| c.as_os_str().to_str())
        .map(str::trim)
        .unwrap_or("");

    let cleaned: String = candidate
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .collect();
    let cleaned = cleaned.trim_matches('.');

    let is_reserved = cleaned.is_empty()
        || cleaned.eq_ignore_ascii_case(METADATA_FILE_NAME)
        || cleaned.eq_ignore_ascii_case("stitch.json")
        || cleaned.eq_ignore_ascii_case(README_FILE_NAME);

    if is_reserved {
        return format!("{}.md", slugify(fallback_title, "design-area"));
    }

    if cleaned.to_ascii_lowercase().ends_with(".md") {
        let stem = cleaned[..cleaned.len() - 3].trim_matches('.');
        if stem.is_empty() || stem.eq_ignore_ascii_case("readme") {
            format!("{}.md", slugify(fallback_title, "design-area"))
        } else {
            format!("{stem}.md")
        }
    } else {
        format!("{cleaned}.md")
    }
}

/// Computes the next numbered area filename (e.g. `01-system-architecture.md`)
/// guaranteed unique against existing areas.
pub fn next_area_filename(existing: &[DesignArea], title: &str) -> String {
    let used: HashSet<String> = existing
        .iter()
        .map(|a| a.file.to_ascii_lowercase())
        .collect();
    let base_slug = slugify(title, "design-area");
    let mut index = existing.len() + 1;
    loop {
        let candidate = format!("{index:02}-{base_slug}.md");
        if !used.contains(&candidate.to_ascii_lowercase()) {
            return candidate;
        }
        index += 1;
    }
}

/// Creates a new project subdirectory under `base_dir` and writes `.stitch.json`.
pub fn create_project(
    base_dir: &Path,
    name: &str,
    initial_context: &str,
) -> anyhow::Result<LoadedProject> {
    let trimmed_name = name.trim();
    if trimmed_name.is_empty() {
        anyhow::bail!("Project name is required.");
    }

    std::fs::create_dir_all(base_dir).with_context(|| {
        format!(
            "Failed to create solution design base directory {}",
            base_dir.display()
        )
    })?;

    let base_slug = slugify(trimmed_name, "solution-design");
    let mut slug = base_slug.clone();
    let mut suffix = 2usize;
    while base_dir.join(&slug).exists() {
        slug = format!("{base_slug}-{suffix}");
        suffix += 1;
    }

    let project_dir = base_dir.join(&slug);
    std::fs::create_dir_all(&project_dir).with_context(|| {
        format!(
            "Failed to create project directory {}",
            project_dir.display()
        )
    })?;

    let now = now_rfc3339();
    let project = LoadedProject {
        dir: project_dir,
        metadata: DesignProjectMetadata {
            version: 1,
            name: trimmed_name.to_string(),
            slug,
            initial_context: initial_context.trim().to_string(),
            summary: String::new(),
            ground_rules_completed: false,
            ground_rules_status: Some(GroundRulesStatus::Pending),
            created_at: now.clone(),
            updated_at: now,
            areas: Vec::new(),
        },
    };
    save_project_metadata(&project)?;
    Ok(project)
}

/// Atomically writes `.stitch.json` inside `project.dir`.
pub fn save_project_metadata(project: &LoadedProject) -> anyhow::Result<()> {
    std::fs::create_dir_all(&project.dir).with_context(|| {
        format!(
            "Failed to ensure project directory {}",
            project.dir.display()
        )
    })?;
    let meta_path = project.dir.join(METADATA_FILE_NAME);
    let tmp_path = project.dir.join(".stitch.json.tmp");
    let json = serde_json::to_string_pretty(&project.metadata)
        .context("Failed to serialize .stitch.json metadata")?;
    std::fs::write(&tmp_path, json)
        .with_context(|| format!("Failed to write temporary {}", tmp_path.display()))?;
    std::fs::rename(&tmp_path, &meta_path)
        .with_context(|| format!("Failed to persist {}", meta_path.display()))?;
    Ok(())
}

/// Lists all valid Stitch solution design projects under `base_dir`, sorted by `updated_at` descending.
pub fn list_projects(base_dir: &Path) -> anyhow::Result<Vec<LoadedProject>> {
    if !base_dir.exists() {
        return Ok(Vec::new());
    }
    if !base_dir.is_dir() {
        anyhow::bail!(
            "Solution design base path is not a directory: {}",
            base_dir.display()
        );
    }

    let mut projects = Vec::new();
    let entries = std::fs::read_dir(base_dir)
        .with_context(|| format!("Failed to read directory {}", base_dir.display()))?;

    for entry in entries {
        let Ok(entry) = entry else {
            continue;
        };
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if !path.join(METADATA_FILE_NAME).is_file() {
            continue;
        }
        match load_project(&path) {
            Ok(project) => projects.push(project),
            Err(err) => {
                eprintln!(
                    "Warning: skipping malformed solution design project at {}: {err}",
                    path.display()
                );
            }
        }
    }

    projects.sort_by(|a, b| b.metadata.updated_at.cmp(&a.metadata.updated_at));
    Ok(projects)
}

/// Loads `.stitch.json` from `project_dir`.
pub fn load_project(project_dir: &Path) -> anyhow::Result<LoadedProject> {
    let meta_path = project_dir.join(METADATA_FILE_NAME);
    let raw = std::fs::read_to_string(&meta_path)
        .with_context(|| format!("Failed to read {}", meta_path.display()))?;
    let metadata: DesignProjectMetadata = serde_json::from_str(&raw)
        .with_context(|| format!("Failed to parse {}", meta_path.display()))?;
    Ok(LoadedProject {
        dir: project_dir.to_path_buf(),
        metadata,
    })
}

/// Validates that `relative_file` is a single normal relative filename (never `.stitch.json` or traversal)
/// and returns its resolved path inside `project_dir`.
fn resolve_project_file_path(project_dir: &Path, relative_file: &str) -> anyhow::Result<PathBuf> {
    let trimmed = relative_file.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case(METADATA_FILE_NAME)
        || trimmed.eq_ignore_ascii_case(".stitch.json.tmp")
    {
        anyhow::bail!("Invalid project document filename: {relative_file}");
    }

    let rel_path = Path::new(trimmed);
    let mut components = rel_path.components();
    let Some(Component::Normal(file_name)) = components.next() else {
        anyhow::bail!("Project document must be a single relative filename: {relative_file}");
    };
    if components.next().is_some() {
        anyhow::bail!("Nested or traversal paths are not allowed: {relative_file}");
    }

    Ok(project_dir.join(file_name))
}

/// Reads a single relative markdown file from `project_dir`, rejecting traversal or `.stitch.json`.
pub fn read_project_file(project_dir: &Path, relative_file: &str) -> anyhow::Result<String> {
    let full_path = resolve_project_file_path(project_dir, relative_file)?;
    std::fs::read_to_string(&full_path)
        .with_context(|| format!("Failed to read {}", full_path.display()))
}

/// Atomically writes a single relative markdown file inside `project_dir`, rejecting traversal or `.stitch.json`.
pub fn write_project_file(
    project_dir: &Path,
    relative_file: &str,
    content: &str,
) -> anyhow::Result<()> {
    let full_path = resolve_project_file_path(project_dir, relative_file)?;
    let file_name = full_path
        .file_name()
        .and_then(|n| n.to_str())
        .context("Invalid project document filename")?;
    std::fs::create_dir_all(project_dir).with_context(|| {
        format!(
            "Failed to ensure project directory {}",
            project_dir.display()
        )
    })?;

    // Hidden non-.md temp file ensures `reconcile_ground_rules_areas` never treats it as a design area.
    let tmp_path = project_dir.join(format!(".{file_name}.tmp"));
    std::fs::write(&tmp_path, content)
        .with_context(|| format!("Failed to write temporary {}", tmp_path.display()))?;
    if let Err(err) = std::fs::rename(&tmp_path, &full_path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err).with_context(|| format!("Failed to persist {}", full_path.display()));
    }
    Ok(())
}

fn extract_heading_or_stem(path: &Path, fallback_stem: &str) -> String {
    if let Ok(content) = std::fs::read_to_string(path)
        && let Some(heading) = content
            .lines()
            .map(str::trim)
            .find(|line| line.starts_with('#'))
    {
        let title = heading.trim_start_matches('#').trim();
        if !title.is_empty() {
            return title.to_string();
        }
    }
    fallback_stem
        .split(['-', '_'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Reconciles `project.metadata.areas` after a Ground Rules (or README refinement) session,
/// preserving existing area statuses/timestamps and discovering any extra `.md` files written on disk.
#[allow(dead_code)]
pub fn reconcile_ground_rules_areas(
    project: &mut LoadedProject,
    reported: &[ReportedArea],
) -> anyhow::Result<()> {
    reconcile_ground_rules_with_status(project, reported, None, GroundRulesStatus::Completed)
}

/// Reconciles `project.metadata.areas` after a Ground Rules (or README refinement) session,
/// updating Ground Rules status to `status` and persisting `.stitch.json`.
pub fn reconcile_ground_rules_with_status(
    project: &mut LoadedProject,
    reported: &[ReportedArea],
    project_summary: Option<&str>,
    status: GroundRulesStatus,
) -> anyhow::Result<()> {
    let now = now_rfc3339();
    let previous_areas = std::mem::take(&mut project.metadata.areas);
    let mut updated_areas: Vec<DesignArea> = Vec::new();
    let mut seen_files: HashSet<String> = HashSet::new();
    let mut seen_ids: HashSet<String> = HashSet::new();

    for item in reported {
        let title = item.title.trim();
        let effective_title = if title.is_empty() {
            "Design Area".to_string()
        } else {
            title.to_string()
        };
        let file = sanitize_relative_md_file(&item.file, &effective_title);
        let file_lower = file.to_ascii_lowercase();
        if !seen_files.insert(file_lower.clone()) {
            continue;
        }

        let base_id = item
            .id
            .as_deref()
            .map(|id| slugify(id, "area"))
            .unwrap_or_else(|| slugify(&effective_title, "area"));
        let mut id = base_id.clone();
        let mut idx = 2usize;
        while !seen_ids.insert(id.clone()) {
            id = format!("{base_id}-{idx}");
            idx += 1;
        }

        let existing = previous_areas.iter().find(|prev| {
            prev.file.eq_ignore_ascii_case(&file) || (!prev.id.is_empty() && prev.id == id)
        });

        let (status, created_at, existing_summary) = match existing {
            Some(prev) => (prev.status, prev.created_at.clone(), prev.summary.clone()),
            None => (AreaStatus::Planned, now.clone(), String::new()),
        };

        let summary = {
            let s = item.summary.trim();
            if s.is_empty() {
                existing_summary
            } else {
                s.to_string()
            }
        };

        updated_areas.push(DesignArea {
            id,
            title: effective_title,
            file,
            summary,
            status,
            created_at,
            updated_at: now.clone(),
        });
    }

    // Preserve any previously tracked areas whose files still exist on disk even if omitted from JSONL.
    for prev in previous_areas {
        let file_lower = prev.file.to_ascii_lowercase();
        if seen_files.contains(&file_lower) {
            continue;
        }
        if project.dir.join(&prev.file).is_file() {
            seen_files.insert(file_lower);
            let mut id = prev.id.clone();
            if id.is_empty() || !seen_ids.insert(id.clone()) {
                let base_id = slugify(&prev.title, "area");
                id = base_id.clone();
                let mut idx = 2usize;
                while !seen_ids.insert(id.clone()) {
                    id = format!("{base_id}-{idx}");
                    idx += 1;
                }
            }
            updated_areas.push(DesignArea { id, ..prev });
        }
    }

    // Discover any additional `.md` files created by Copilot in `project.dir` (excluding README.md).
    if let Ok(entries) = std::fs::read_dir(&project.dir) {
        let mut extra_files: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
            })
            .collect();
        extra_files.sort();

        for path in extra_files {
            let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if file_name.eq_ignore_ascii_case(README_FILE_NAME) {
                continue;
            }
            let file_lower = file_name.to_ascii_lowercase();
            if !seen_files.insert(file_lower) {
                continue;
            }
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("design-area");
            let title = extract_heading_or_stem(&path, stem);
            let base_id = slugify(&title, "area");
            let mut id = base_id.clone();
            let mut idx = 2usize;
            while !seen_ids.insert(id.clone()) {
                id = format!("{base_id}-{idx}");
                idx += 1;
            }
            updated_areas.push(DesignArea {
                id,
                title,
                file: file_name.to_string(),
                summary: String::new(),
                status: AreaStatus::Planned,
                created_at: now.clone(),
                updated_at: now.clone(),
            });
        }
    }

    if let Some(normalized) = project_summary
        .map(normalize_single_line)
        .filter(|s| !s.is_empty())
    {
        project.metadata.summary = normalized;
    }

    project.metadata.set_ground_rules_status(status);
    project.metadata.updated_at = now;
    project.metadata.areas = updated_areas;
    save_project_metadata(project)?;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AreaSaveMode {
    /// Full area design or new-area interview completed -> `Drafted`.
    Completed,
    /// Interview or refinement saved & paused early -> `Active`.
    PausedActive,
    /// Targeted refinement completed -> preserves `Finalized` and `Active`, else `Drafted`.
    Refined,
}

/// Records completion or early-pause of an area design, new area, or area refinement session and persists `.stitch.json`.
pub fn record_area_saved(
    project: &mut LoadedProject,
    existing_area_id: Option<&str>,
    fallback_title: &str,
    reported_file: Option<&str>,
    summary: Option<&str>,
    mode: AreaSaveMode,
) -> anyhow::Result<DesignArea> {
    let now = now_rfc3339();
    let sanitized_reported = reported_file
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|raw| sanitize_relative_md_file(raw, fallback_title));

    let matched_idx = project.metadata.areas.iter().position(|area| {
        existing_area_id.is_some_and(|id| area.id == id)
            || sanitized_reported
                .as_deref()
                .is_some_and(|f| area.file.eq_ignore_ascii_case(f))
    });

    let result_area = if let Some(idx) = matched_idx {
        let area = &mut project.metadata.areas[idx];
        if let Some(new_file) = sanitized_reported
            && project.dir.join(&new_file).is_file()
        {
            area.file = new_file;
        }
        if let Some(s) = summary.map(str::trim).filter(|s| !s.is_empty()) {
            area.summary = s.to_string();
        }
        match mode {
            AreaSaveMode::Completed => area.status = AreaStatus::Drafted,
            AreaSaveMode::PausedActive => area.status = AreaStatus::Active,
            AreaSaveMode::Refined => {
                if !matches!(area.status, AreaStatus::Finalized | AreaStatus::Active) {
                    area.status = AreaStatus::Drafted;
                }
            }
        }
        area.updated_at = now.clone();
        area.clone()
    } else {
        let title = {
            let t = fallback_title.trim();
            if t.is_empty() {
                "Design Area".to_string()
            } else {
                t.to_string()
            }
        };
        let file = sanitized_reported
            .unwrap_or_else(|| next_area_filename(&project.metadata.areas, &title));
        let base_id = slugify(&title, "area");
        let mut id = base_id.clone();
        let mut idx = 2usize;
        while project.metadata.areas.iter().any(|a| a.id == id) {
            id = format!("{base_id}-{idx}");
            idx += 1;
        }
        let status = match mode {
            AreaSaveMode::PausedActive => AreaStatus::Active,
            AreaSaveMode::Completed | AreaSaveMode::Refined => AreaStatus::Drafted,
        };
        let area = DesignArea {
            id,
            title,
            file,
            summary: summary.map(str::trim).unwrap_or("").to_string(),
            status,
            created_at: now.clone(),
            updated_at: now.clone(),
        };
        project.metadata.areas.push(area.clone());
        area
    };

    project.metadata.updated_at = now;
    save_project_metadata(project)?;
    Ok(result_area)
}

/// Records completion of an area design, new area, or area refinement session and persists `.stitch.json`.
#[allow(dead_code)]
pub fn record_area_completed(
    project: &mut LoadedProject,
    existing_area_id: Option<&str>,
    fallback_title: &str,
    reported_file: Option<&str>,
    summary: Option<&str>,
    preserve_finalized: bool,
) -> anyhow::Result<DesignArea> {
    let mode = if preserve_finalized {
        AreaSaveMode::Refined
    } else {
        AreaSaveMode::Completed
    };
    record_area_saved(
        project,
        existing_area_id,
        fallback_title,
        reported_file,
        summary,
        mode,
    )
}

/// Updates an area's status (e.g. `Drafted` <-> `Finalized`) and persists `.stitch.json`.
pub fn set_area_status(
    project: &mut LoadedProject,
    area_id: &str,
    status: AreaStatus,
) -> anyhow::Result<()> {
    let now = now_rfc3339();
    let Some(area) = project.metadata.areas.iter_mut().find(|a| a.id == area_id) else {
        anyhow::bail!("Area '{area_id}' not found in project metadata.");
    };
    area.status = status;
    area.updated_at = now.clone();
    project.metadata.updated_at = now;
    save_project_metadata(project)?;
    Ok(())
}

/// Updates `updated_at` on the matching area (preserving its status) and project metadata,
/// then persists `.stitch.json`.
pub fn touch_project_document(
    project: &mut LoadedProject,
    relative_file: &str,
) -> anyhow::Result<()> {
    let now = now_rfc3339();
    if let Some(area) = project
        .metadata
        .areas
        .iter_mut()
        .find(|a| a.file.eq_ignore_ascii_case(relative_file))
    {
        area.updated_at = now.clone();
    }
    project.metadata.updated_at = now;
    save_project_metadata(project)?;
    Ok(())
}

/// Opens a directory in the OS file manager (Finder / Explorer / xdg-open).
pub fn open_directory_in_os(dir: &Path) -> anyhow::Result<()> {
    if !dir.is_dir() {
        anyhow::bail!("Directory does not exist: {}", dir.display());
    }

    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = std::process::Command::new("open");
        c.arg(dir);
        c
    };

    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = std::process::Command::new("explorer");
        c.arg(dir);
        c
    };

    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    let mut cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(dir);
        c
    };

    cmd.spawn()
        .with_context(|| format!("Failed to open directory {}", dir.display()))?;
    Ok(())
}

/// Returns the user-facing OS trash/recycle bin name for the current platform.
pub fn os_trash_name() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "Recycle Bin"
    }
    #[cfg(not(target_os = "windows"))]
    {
        "Trash"
    }
}

/// Errors returned when trashing or permanently deleting a Solution Designer project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrashProjectError {
    /// The project directory no longer exists on disk.
    NotFound(PathBuf),
    /// Safety validation failed (not a direct project child of `base_dir`, symlink, or missing `.stitch.json`).
    InvalidTarget(String),
    /// Moving to the OS trash failed (or permanent deletion failed).
    TrashFailed(String),
}

impl std::fmt::Display for TrashProjectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound(path) => {
                write!(f, "Project directory does not exist: {}", path.display())
            }
            Self::InvalidTarget(msg) | Self::TrashFailed(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for TrashProjectError {}

fn validate_project_dir_for_deletion(
    base_dir: &Path,
    project_dir: &Path,
) -> Result<PathBuf, TrashProjectError> {
    if !base_dir.is_dir() {
        return Err(TrashProjectError::InvalidTarget(format!(
            "Solution design base directory does not exist: {}",
            base_dir.display()
        )));
    }

    let meta = match std::fs::symlink_metadata(project_dir) {
        Ok(m) => m,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Err(TrashProjectError::NotFound(project_dir.to_path_buf()));
        }
        Err(err) => {
            return Err(TrashProjectError::InvalidTarget(format!(
                "Unable to inspect project directory {}: {err}",
                project_dir.display()
            )));
        }
    };

    if meta.file_type().is_symlink() {
        return Err(TrashProjectError::InvalidTarget(format!(
            "Refusing to delete symlinked project directory: {}",
            project_dir.display()
        )));
    }
    if !meta.is_dir() {
        return Err(TrashProjectError::InvalidTarget(format!(
            "Project path is not a directory: {}",
            project_dir.display()
        )));
    }

    let canon_base = std::fs::canonicalize(base_dir).map_err(|err| {
        TrashProjectError::InvalidTarget(format!(
            "Failed to resolve base directory {}: {err}",
            base_dir.display()
        ))
    })?;
    let canon_project = std::fs::canonicalize(project_dir).map_err(|err| {
        TrashProjectError::InvalidTarget(format!(
            "Failed to resolve project directory {}: {err}",
            project_dir.display()
        ))
    })?;

    if canon_project == canon_base || canon_project.parent() != Some(canon_base.as_path()) {
        return Err(TrashProjectError::InvalidTarget(format!(
            "Refusing to delete directory outside the Solution Design base directory: {}",
            project_dir.display()
        )));
    }

    if !canon_project.join(METADATA_FILE_NAME).is_file() {
        return Err(TrashProjectError::InvalidTarget(format!(
            "Refusing to delete directory without {METADATA_FILE_NAME}: {}",
            project_dir.display()
        )));
    }

    Ok(canon_project)
}

#[cfg(any(target_os = "windows", test))]
fn strip_windows_verbatim_prefix(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

fn move_dir_to_os_trash(dir: &Path) -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    {
        use objc2_foundation::{NSFileManager, NSString, NSURL};

        let dir_str = dir
            .to_str()
            .context("Project directory path is not valid UTF-8")?;
        let ns_path = NSString::from_str(dir_str);
        let url = NSURL::fileURLWithPath_isDirectory(&ns_path, true);
        let fm = NSFileManager::defaultManager();
        fm.trashItemAtURL_resultingItemURL_error(&url, None)
            .map_err(|err| anyhow::anyhow!("{}", err.localizedDescription()))?;
        if dir.exists() {
            anyhow::bail!(
                "Directory still exists after moving to Trash: {}",
                dir.display()
            );
        }
        Ok(())
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt as _;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let clean_path = strip_windows_verbatim_prefix(dir);
        let script = "$ErrorActionPreference = 'Stop'; Add-Type -AssemblyName Microsoft.VisualBasic; [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteDirectory($env:STITCH_TRASH_PATH, [Microsoft.VisualBasic.FileIO.UIOption]::OnlyErrorDialogs, [Microsoft.VisualBasic.FileIO.RecycleOption]::SendToRecycleBin, [Microsoft.VisualBasic.FileIO.UICancelOption]::ThrowException)";

        let output = std::process::Command::new("powershell.exe")
            .creation_flags(CREATE_NO_WINDOW)
            .env("STITCH_TRASH_PATH", &clean_path)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                script,
            ])
            .output()
            .with_context(|| {
                format!(
                    "Failed to invoke PowerShell to move {} to Recycle Bin",
                    clean_path.display()
                )
            })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let detail = if !stderr.is_empty() { stderr } else { stdout };
            anyhow::bail!(
                "Recycle Bin move failed ({}): {}",
                output.status,
                if detail.is_empty() {
                    "unknown error".to_string()
                } else {
                    detail
                }
            );
        }

        if dir.exists() {
            anyhow::bail!(
                "Directory still exists after moving to Recycle Bin: {}",
                clean_path.display()
            );
        }
        Ok(())
    }

    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        let mut errors = Vec::new();
        let candidates: [(&str, &[&str]); 3] = [
            ("gio", &["trash", "--"]),
            ("trash-put", &["--"]),
            ("kioclient5", &["move"]),
        ];

        for (bin, prefix_args) in candidates {
            let mut cmd = std::process::Command::new(bin);
            cmd.args(prefix_args).arg(dir);
            if bin == "kioclient5" {
                cmd.arg("trash:/");
            }
            match cmd.output() {
                Ok(out) if out.status.success() && !dir.exists() => return Ok(()),
                Ok(out) => {
                    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    let detail = if stderr.is_empty() {
                        format!("exit {}", out.status)
                    } else {
                        stderr
                    };
                    errors.push(format!("{bin}: {detail}"));
                }
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                    errors.push(format!("{bin}: not installed"));
                }
                Err(err) => {
                    errors.push(format!("{bin}: {err}"));
                }
            }
        }

        anyhow::bail!("No working OS trash utility found ({})", errors.join("; "))
    }
}

/// Validates that `project_dir` is a direct Stitch project child of `base_dir` and moves it
/// to the OS Trash / Recycle Bin.
pub fn trash_project(base_dir: &Path, project_dir: &Path) -> Result<(), TrashProjectError> {
    let validated = validate_project_dir_for_deletion(base_dir, project_dir)?;
    move_dir_to_os_trash(&validated).map_err(|err| TrashProjectError::TrashFailed(err.to_string()))
}

/// Validates that `project_dir` is a direct Stitch project child of `base_dir` and permanently
/// removes it from disk.
pub fn delete_project_permanently(
    base_dir: &Path,
    project_dir: &Path,
) -> Result<(), TrashProjectError> {
    let validated = validate_project_dir_for_deletion(base_dir, project_dir)?;
    std::fs::remove_dir_all(&validated).map_err(|err| {
        TrashProjectError::TrashFailed(format!(
            "Failed to permanently delete {}: {err}",
            validated.display()
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        std::env::temp_dir().join(format!("stitch-sd-test-{name}-{nanos}"))
    }

    #[test]
    fn create_project_handles_slug_collisions_and_round_trips() {
        let base = temp_dir("create");
        let p1 = create_project(&base, "Payments Platform!", "Build a ledger").expect("p1");
        assert_eq!(p1.metadata.slug, "payments-platform");
        assert!(p1.dir.join(METADATA_FILE_NAME).is_file());

        let p2 = create_project(&base, "Payments Platform", "Second one").expect("p2");
        assert_eq!(p2.metadata.slug, "payments-platform-2");

        let loaded = load_project(&p1.dir).expect("load p1");
        assert_eq!(loaded.metadata.name, "Payments Platform!");
        assert_eq!(loaded.metadata.initial_context, "Build a ledger");
        assert!(!loaded.metadata.ground_rules_completed);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn list_projects_sorts_by_updated_desc_and_skips_malformed_dirs() {
        let base = temp_dir("list");
        assert!(list_projects(&base).expect("missing base").is_empty());

        let mut p1 = create_project(&base, "Older Project", "ctx").expect("p1");
        p1.metadata.updated_at = "2026-01-01T00:00:00Z".to_string();
        save_project_metadata(&p1).expect("save p1");

        let mut p2 = create_project(&base, "Newer Project", "ctx").expect("p2");
        p2.metadata.updated_at = "2026-02-01T00:00:00Z".to_string();
        save_project_metadata(&p2).expect("save p2");

        let broken = base.join("broken-dir");
        std::fs::create_dir_all(&broken).expect("broken dir");
        std::fs::write(broken.join(METADATA_FILE_NAME), "{not valid json").expect("broken meta");

        let listed = list_projects(&base).expect("list");
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].metadata.name, "Newer Project");
        assert_eq!(listed[1].metadata.name, "Older Project");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn sanitize_relative_md_file_rejects_traversal_and_reserved_names() {
        assert_eq!(
            sanitize_relative_md_file("../../etc/passwd", "Auth Flow"),
            "passwd.md"
        );
        assert_eq!(
            sanitize_relative_md_file(".stitch.json", "Auth Flow"),
            "auth-flow.md"
        );
        assert_eq!(
            sanitize_relative_md_file("README.md", "Auth Flow"),
            "auth-flow.md"
        );
        assert_eq!(
            sanitize_relative_md_file("01-api-gateway.md", "API Gateway"),
            "01-api-gateway.md"
        );
        assert_eq!(
            sanitize_relative_md_file("02-data-model", "Data Model"),
            "02-data-model.md"
        );
    }

    #[test]
    fn read_project_file_rejects_traversal_and_metadata() {
        let base = temp_dir("read");
        let p = create_project(&base, "Demo", "ctx").expect("project");
        std::fs::write(p.dir.join("README.md"), "# Demo").expect("write readme");

        assert_eq!(
            read_project_file(&p.dir, "README.md").expect("read readme"),
            "# Demo"
        );
        assert!(read_project_file(&p.dir, ".stitch.json").is_err());
        assert!(read_project_file(&p.dir, "../secret.md").is_err());
        assert!(read_project_file(&p.dir, "sub/nested.md").is_err());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn reconcile_ground_rules_merges_existing_and_discovers_unreported_md_files() {
        let base = temp_dir("reconcile");
        let mut p = create_project(&base, "Platform", "ctx").expect("project");
        p.metadata.areas.push(DesignArea {
            id: "auth".to_string(),
            title: "Auth".to_string(),
            file: "01-auth.md".to_string(),
            summary: "Old summary".to_string(),
            status: AreaStatus::Drafted,
            created_at: "2026-01-01T00:00:00Z".to_string(),
            updated_at: "2026-01-01T00:00:00Z".to_string(),
        });

        std::fs::write(p.dir.join("README.md"), "# Platform").expect("readme");
        std::fs::write(p.dir.join("01-auth.md"), "# Auth").expect("auth");
        std::fs::write(p.dir.join("02-storage.md"), "# Storage Layer\n\nStub").expect("storage");

        let reported = vec![ReportedArea {
            id: Some("auth".to_string()),
            title: "Authentication & AuthZ".to_string(),
            file: "01-auth.md".to_string(),
            summary: "New summary".to_string(),
        }];

        reconcile_ground_rules_areas(&mut p, &reported).expect("reconcile");
        assert!(p.metadata.ground_rules_completed);
        assert_eq!(p.metadata.areas.len(), 2);
        assert_eq!(p.metadata.areas[0].status, AreaStatus::Drafted);
        assert_eq!(p.metadata.areas[0].summary, "New summary");
        assert_eq!(p.metadata.areas[1].title, "Storage Layer");
        assert_eq!(p.metadata.areas[1].file, "02-storage.md");
        assert_eq!(p.metadata.areas[1].status, AreaStatus::Planned);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn record_area_completed_and_set_status_update_and_insert() {
        let base = temp_dir("record-area");
        let mut p = create_project(&base, "Orders", "ctx").expect("project");
        std::fs::write(p.dir.join("01-checkout.md"), "# Checkout").expect("checkout");

        let created = record_area_completed(
            &mut p,
            None,
            "Checkout Flow",
            Some("01-checkout.md"),
            Some("Handles cart to order transition."),
            false,
        )
        .expect("insert area");
        assert_eq!(created.status, AreaStatus::Drafted);
        assert_eq!(p.metadata.areas.len(), 1);

        set_area_status(&mut p, &created.id, AreaStatus::Finalized).expect("finalize");
        assert_eq!(p.metadata.areas[0].status, AreaStatus::Finalized);

        // Refining with preserve_finalized = true keeps Finalized status.
        let refined = record_area_completed(
            &mut p,
            Some(&created.id),
            "Checkout Flow",
            Some("01-checkout.md"),
            None,
            true,
        )
        .expect("refine");
        assert_eq!(refined.status, AreaStatus::Finalized);

        // Re-designing with preserve_finalized = false resets to Drafted.
        let redesigned = record_area_completed(
            &mut p,
            Some(&created.id),
            "Checkout Flow",
            Some("01-checkout.md"),
            None,
            false,
        )
        .expect("redesign");
        assert_eq!(redesigned.status, AreaStatus::Drafted);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn write_project_file_writes_atomically_and_rejects_traversal_and_metadata() {
        let base = temp_dir("write");
        let p = create_project(&base, "Demo", "ctx").expect("project");

        write_project_file(&p.dir, "README.md", "# Initial").expect("write readme");
        assert_eq!(
            read_project_file(&p.dir, "README.md").expect("read readme"),
            "# Initial"
        );
        assert!(!p.dir.join(".README.md.tmp").exists());

        write_project_file(&p.dir, "01-api.md", "# API\n\nUpdated").expect("write area");
        assert_eq!(
            read_project_file(&p.dir, "01-api.md").expect("read area"),
            "# API\n\nUpdated"
        );
        assert!(!p.dir.join(".01-api.md.tmp").exists());

        assert!(write_project_file(&p.dir, ".stitch.json", "{}").is_err());
        assert!(write_project_file(&p.dir, ".stitch.json.tmp", "{}").is_err());
        assert!(write_project_file(&p.dir, "../escape.md", "bad").is_err());
        assert!(write_project_file(&p.dir, "sub/nested.md", "bad").is_err());
        assert!(write_project_file(&p.dir, "", "bad").is_err());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn touch_project_document_updates_area_and_project_timestamps() {
        let base = temp_dir("touch");
        let mut p = create_project(&base, "Touch Demo", "ctx").expect("project");
        p.metadata.updated_at = "2020-01-01T00:00:00Z".to_string();
        p.metadata.areas.push(DesignArea {
            id: "api".to_string(),
            title: "API".to_string(),
            file: "01-api.md".to_string(),
            summary: "Public API".to_string(),
            status: AreaStatus::Planned,
            created_at: "2020-01-01T00:00:00Z".to_string(),
            updated_at: "2020-01-01T00:00:00Z".to_string(),
        });
        save_project_metadata(&p).expect("save");

        touch_project_document(&mut p, "01-api.md").expect("touch area");
        assert_ne!(p.metadata.areas[0].updated_at, "2020-01-01T00:00:00Z");
        assert_ne!(p.metadata.updated_at, "2020-01-01T00:00:00Z");
        assert_eq!(p.metadata.areas[0].status, AreaStatus::Planned);

        let prev_area_ts = p.metadata.areas[0].updated_at.clone();
        p.metadata.updated_at = "2020-01-01T00:00:00Z".to_string();
        touch_project_document(&mut p, "README.md").expect("touch readme");
        assert_ne!(p.metadata.updated_at, "2020-01-01T00:00:00Z");
        assert_eq!(p.metadata.areas[0].updated_at, prev_area_ts);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn legacy_metadata_without_ground_rules_status_falls_back_to_bool() {
        let completed_json = r#"{
            "version": 1,
            "name": "Legacy",
            "slug": "legacy",
            "initialContext": "",
            "groundRulesCompleted": true,
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-01T00:00:00Z",
            "areas": []
        }"#;
        let completed: DesignProjectMetadata =
            serde_json::from_str(completed_json).expect("deserialize completed");
        assert_eq!(
            completed.effective_ground_rules_status(),
            GroundRulesStatus::Completed
        );

        let pending_json = completed_json.replace("true", "false");
        let pending: DesignProjectMetadata =
            serde_json::from_str(&pending_json).expect("deserialize pending");
        assert_eq!(
            pending.effective_ground_rules_status(),
            GroundRulesStatus::Pending
        );
    }

    #[test]
    fn active_status_round_trips_and_saves_correctly() {
        let area_json = serde_json::to_string(&AreaStatus::Active).expect("serialize area");
        assert_eq!(area_json, "\"active\"");
        assert_eq!(
            serde_json::from_str::<AreaStatus>(&area_json).expect("deserialize area"),
            AreaStatus::Active
        );

        let gr_json =
            serde_json::to_string(&GroundRulesStatus::Active).expect("serialize ground rules");
        assert_eq!(gr_json, "\"active\"");
        assert_eq!(
            serde_json::from_str::<GroundRulesStatus>(&gr_json).expect("deserialize gr"),
            GroundRulesStatus::Active
        );

        let base = temp_dir("active-save");
        let mut p = create_project(&base, "Active Demo", "ctx").expect("project");
        assert_eq!(
            p.metadata.effective_ground_rules_status(),
            GroundRulesStatus::Pending
        );

        std::fs::write(p.dir.join("README.md"), "# Active Demo").expect("readme");
        std::fs::write(p.dir.join("01-api.md"), "# API").expect("api");
        reconcile_ground_rules_with_status(
            &mut p,
            &[ReportedArea {
                id: Some("api".to_string()),
                title: "API".to_string(),
                file: "01-api.md".to_string(),
                summary: "Public API".to_string(),
            }],
            None,
            GroundRulesStatus::Active,
        )
        .expect("reconcile active");
        assert_eq!(
            p.metadata.effective_ground_rules_status(),
            GroundRulesStatus::Active
        );
        assert!(!p.metadata.ground_rules_completed);

        // Pause existing Planned area -> Active
        let paused = record_area_saved(
            &mut p,
            Some("api"),
            "API",
            Some("01-api.md"),
            Some("Partial API notes"),
            AreaSaveMode::PausedActive,
        )
        .expect("pause api");
        assert_eq!(paused.status, AreaStatus::Active);

        // Targeted refine preserves Active status
        let refined_active = record_area_saved(
            &mut p,
            Some("api"),
            "API",
            Some("01-api.md"),
            None,
            AreaSaveMode::Refined,
        )
        .expect("refine active");
        assert_eq!(refined_active.status, AreaStatus::Active);

        // Reconciling Ground Rules to Completed preserves Active area status
        reconcile_ground_rules_with_status(
            &mut p,
            &[ReportedArea {
                id: Some("api".to_string()),
                title: "API".to_string(),
                file: "01-api.md".to_string(),
                summary: "Public API".to_string(),
            }],
            None,
            GroundRulesStatus::Completed,
        )
        .expect("complete gr");
        assert_eq!(
            p.metadata.effective_ground_rules_status(),
            GroundRulesStatus::Completed
        );
        assert!(p.metadata.ground_rules_completed);
        assert_eq!(p.metadata.areas[0].status, AreaStatus::Active);

        // Completing resumed area advances Active -> Drafted
        let completed_area = record_area_saved(
            &mut p,
            Some("api"),
            "API",
            Some("01-api.md"),
            Some("Full API"),
            AreaSaveMode::Completed,
        )
        .expect("complete api");
        assert_eq!(completed_area.status, AreaStatus::Drafted);

        // New area paused early -> inserted with Active status
        std::fs::write(p.dir.join("02-events.md"), "# Events").expect("events");
        let new_paused = record_area_saved(
            &mut p,
            None,
            "Events",
            Some("02-events.md"),
            Some("Early event notes"),
            AreaSaveMode::PausedActive,
        )
        .expect("pause new area");
        assert_eq!(new_paused.status, AreaStatus::Active);
        assert_eq!(p.metadata.areas.len(), 2);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn project_summary_deserializes_with_default_and_list_summary_falls_back() {
        let legacy_json = r#"{
            "version": 1,
            "name": "Legacy",
            "slug": "legacy",
            "initialContext": "  Build a\n   multi-line   billing engine  ",
            "groundRulesCompleted": true,
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-01T00:00:00Z",
            "areas": []
        }"#;
        let mut meta: DesignProjectMetadata =
            serde_json::from_str(legacy_json).expect("deserialize legacy");
        assert_eq!(meta.summary, "");
        assert_eq!(
            meta.list_summary().as_deref(),
            Some("Build a multi-line billing engine")
        );

        meta.summary = "  Real-time\n  usage metering & invoicing platform.  ".to_string();
        assert_eq!(
            meta.list_summary().as_deref(),
            Some("Real-time usage metering & invoicing platform.")
        );

        meta.summary = " \n\t ".to_string();
        meta.initial_context = "   \n ".to_string();
        assert_eq!(meta.list_summary(), None);
    }

    #[test]
    fn reconcile_ground_rules_persists_updates_and_preserves_project_summary() {
        let base = temp_dir("project-summary");
        let mut p = create_project(&base, "Billing", "Raw initial prompt").expect("project");
        std::fs::write(p.dir.join("README.md"), "# Billing").expect("readme");

        reconcile_ground_rules_with_status(
            &mut p,
            &[],
            Some("Multi-tenant\n  billing and invoicing platform."),
            GroundRulesStatus::Completed,
        )
        .expect("reconcile with summary");
        assert_eq!(
            p.metadata.summary,
            "Multi-tenant billing and invoicing platform."
        );
        let reloaded = load_project(&p.dir).expect("reload");
        assert_eq!(
            reloaded.metadata.summary,
            "Multi-tenant billing and invoicing platform."
        );

        // Passing None or blank preserves the existing summary.
        reconcile_ground_rules_with_status(&mut p, &[], None, GroundRulesStatus::Completed)
            .expect("reconcile None");
        assert_eq!(
            p.metadata.summary,
            "Multi-tenant billing and invoicing platform."
        );

        reconcile_ground_rules_with_status(
            &mut p,
            &[],
            Some(" \n\t "),
            GroundRulesStatus::Completed,
        )
        .expect("reconcile blank");
        assert_eq!(
            p.metadata.summary,
            "Multi-tenant billing and invoicing platform."
        );

        // Passing a new non-empty summary updates it.
        reconcile_ground_rules_with_status(
            &mut p,
            &[],
            Some("Updated billing and ledger reconciliation platform."),
            GroundRulesStatus::Completed,
        )
        .expect("reconcile updated");
        assert_eq!(
            p.metadata.summary,
            "Updated billing and ledger reconciliation platform."
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn delete_project_permanently_removes_valid_project_and_rejects_unsafe_targets() {
        let base = temp_dir("delete-project");
        let outside = temp_dir("delete-outside");
        std::fs::create_dir_all(&outside).expect("outside dir");

        let p1 = create_project(&base, "Alpha Service", "ctx").expect("p1");
        std::fs::write(p1.dir.join("README.md"), "# Alpha").expect("readme");
        let p2 = create_project(&base, "Beta Service", "ctx").expect("p2");

        // Rejects deleting base_dir itself.
        assert!(matches!(
            delete_project_permanently(&base, &base),
            Err(TrashProjectError::InvalidTarget(_))
        ));

        // Rejects deleting a directory outside base_dir.
        std::fs::write(outside.join(METADATA_FILE_NAME), "{}").expect("outside meta");
        assert!(matches!(
            delete_project_permanently(&base, &outside),
            Err(TrashProjectError::InvalidTarget(_))
        ));

        // Rejects deleting a directory inside base_dir that lacks .stitch.json.
        let non_project = base.join("not-a-project");
        std::fs::create_dir_all(&non_project).expect("non_project");
        assert!(matches!(
            delete_project_permanently(&base, &non_project),
            Err(TrashProjectError::InvalidTarget(_))
        ));

        // Rejects nested subdirectory inside a valid project.
        let nested = p1.dir.join("nested");
        std::fs::create_dir_all(&nested).expect("nested");
        std::fs::write(nested.join(METADATA_FILE_NAME), "{}").expect("nested meta");
        assert!(matches!(
            delete_project_permanently(&base, &nested),
            Err(TrashProjectError::InvalidTarget(_))
        ));

        // Rejects symlinked project directories.
        #[cfg(unix)]
        {
            let link_path = base.join("symlink-project");
            std::os::unix::fs::symlink(&outside, &link_path).expect("symlink");
            assert!(matches!(
                delete_project_permanently(&base, &link_path),
                Err(TrashProjectError::InvalidTarget(_))
            ));
            let _ = std::fs::remove_file(&link_path);
        }

        // Valid deletion removes directory and updates list_projects.
        delete_project_permanently(&base, &p1.dir).expect("delete p1");
        assert!(!p1.dir.exists());

        // Missing directory returns NotFound.
        assert!(matches!(
            delete_project_permanently(&base, &p1.dir),
            Err(TrashProjectError::NotFound(_))
        ));

        let remaining = list_projects(&base).expect("list remaining");
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].dir, p2.dir);

        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[test]
    fn strip_windows_verbatim_prefix_normalizes_drive_and_unc_paths() {
        assert_eq!(
            strip_windows_verbatim_prefix(Path::new(r"\\?\C:\Users\dev\proj")),
            PathBuf::from(r"C:\Users\dev\proj")
        );
        assert_eq!(
            strip_windows_verbatim_prefix(Path::new(r"\\?\UNC\server\share\proj")),
            PathBuf::from(r"\\server\share\proj")
        );
        assert_eq!(
            strip_windows_verbatim_prefix(Path::new("/tmp/stitch/proj")),
            PathBuf::from("/tmp/stitch/proj")
        );
    }
}
