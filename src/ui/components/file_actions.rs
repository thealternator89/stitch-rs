use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::{App, ClipboardItem, Context, PathPromptOptions, Window};

use crate::infrastructure::runtime::spawn_tokio;

/// Opens a single-directory native picker and invokes `on_selected` on the UI thread when chosen.
pub fn browse_single_directory(
    prompt: &'static str,
    window: &mut Window,
    cx: &mut App,
    on_selected: impl FnOnce(PathBuf, &mut Window, &mut App) + 'static,
) {
    let receiver = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some(prompt.into()),
    });

    window
        .spawn(cx, async move |cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            let Some(selected) = paths.into_iter().next() else {
                return;
            };
            let _ = cx.update(|window, cx| {
                on_selected(selected, window, cx);
            });
        })
        .detach();
}

/// Tracks transient "Copied!" button feedback with generation-based timer invalidation.
#[derive(Debug, Default, Clone, Copy)]
pub struct CopyFeedbackState {
    copied: bool,
    generation: u64,
}

impl CopyFeedbackState {
    pub fn is_copied(&self) -> bool {
        self.copied
    }

    pub fn mark_copied(&mut self) -> u64 {
        self.copied = true;
        self.generation = self.generation.wrapping_add(1);
        self.generation
    }

    pub fn clear_if_generation(&mut self, generation: u64) -> bool {
        if self.generation == generation && self.copied {
            self.copied = false;
            return true;
        }
        false
    }

    pub fn reset(&mut self) {
        self.copied = false;
        self.generation = self.generation.wrapping_add(1);
    }
}

/// Copies `text` to the system clipboard and resets `CopyFeedbackState` after 2 seconds.
pub fn copy_text_with_feedback<V: 'static>(
    text: String,
    state: &mut CopyFeedbackState,
    cx: &mut Context<V>,
    get_state: impl Fn(&mut V) -> &mut CopyFeedbackState + 'static,
) {
    cx.write_to_clipboard(ClipboardItem::new_string(text));
    let copy_gen = state.mark_copied();
    cx.notify();

    let view = cx.entity();
    cx.spawn(async move |_, cx| {
        cx.background_executor().timer(Duration::from_secs(2)).await;
        view.update(cx, |this, cx| {
            if get_state(this).clear_if_generation(copy_gen) {
                cx.notify();
            }
        });
    })
    .detach();
}

/// Derives a slugged `.md` filename from the document's first `#` heading, falling back to `fallback_filename`.
pub fn suggested_markdown_file_name(markdown: &str, fallback_filename: &str) -> String {
    let title = markdown
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with('#'))
        .map(|l| l.trim_start_matches('#').trim().to_string())
        .unwrap_or_default();
    let mut slug = String::new();
    for c in title.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-');
    let slug: String = slug.chars().take(60).collect();
    let slug = slug.trim_matches('-');
    if slug.is_empty() {
        fallback_filename.to_string()
    } else {
        format!("{slug}.md")
    }
}

/// Prompts for a save path and writes `markdown` asynchronously, reporting the outcome on the UI thread.
pub fn save_markdown_file_dialog(
    start_dir: &Path,
    suggested_name: &str,
    markdown: String,
    window: &mut Window,
    cx: &mut App,
    on_saved: impl FnOnce(Result<String, String>, &mut Window, &mut App) + 'static,
) {
    let receiver = cx.prompt_for_new_path(start_dir, Some(suggested_name));
    window
        .spawn(cx, async move |cx| {
            if let Ok(Ok(Some(path))) = receiver.await {
                let write_path = path.clone();
                let res =
                    spawn_tokio(
                        async move { tokio::fs::write(&write_path, markdown.as_bytes()).await },
                    )
                    .await;
                let outcome = match res {
                    Ok(Ok(())) => Ok(path.to_string_lossy().to_string()),
                    Ok(Err(err)) => Err(err.to_string()),
                    Err(err) => Err(err.to_string()),
                };
                let _ = cx.update(|window, cx| {
                    on_saved(outcome, window, cx);
                });
            }
        })
        .detach();
}

#[cfg(test)]
mod tests {
    use super::{CopyFeedbackState, suggested_markdown_file_name};

    #[test]
    fn suggested_markdown_file_name_uses_first_heading_or_fallback() {
        assert_eq!(
            suggested_markdown_file_name(
                "\n# Invoice Totals & Tax!\n\ntext",
                "code-explanation.md"
            ),
            "invoice-totals-tax.md"
        );
        assert_eq!(
            suggested_markdown_file_name("no heading", "code-explanation.md"),
            "code-explanation.md"
        );
        assert_eq!(
            suggested_markdown_file_name("# ???", "incident-report.md"),
            "incident-report.md"
        );
    }

    #[test]
    fn copy_feedback_state_tracks_generations_and_resets() {
        let mut state = CopyFeedbackState::default();
        assert!(!state.is_copied());

        let g1 = state.mark_copied();
        assert!(state.is_copied());

        let g2 = state.mark_copied();
        assert_ne!(g1, g2);
        assert!(!state.clear_if_generation(g1));
        assert!(state.is_copied());

        assert!(state.clear_if_generation(g2));
        assert!(!state.is_copied());
        assert!(!state.clear_if_generation(g2));

        let g3 = state.mark_copied();
        state.reset();
        assert!(!state.is_copied());
        assert!(!state.clear_if_generation(g3));
    }
}
