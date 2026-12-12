pub const APP_VERSION: &str = env!("STITCH_APP_VERSION");

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const APP_DISPLAY_NAME: &str = "Stitch";
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const WINDOWS_APP_USER_MODEL_ID: &str = "nz.thealternator.Stitch";
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const STITCH_REVIEW_WINDOWS_RUNNING_EVENT_NAME: &str =
    "Local\\nz.thealternator.StitchReview.Running";
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const STITCH_REVIEW_WINDOWS_EXE_NAME: &str = "stitch-review-rs.exe";
pub const STITCH_REVIEW_RUNNING_LOCK_FILE_NAME: &str = "running.lock";

pub const UPDATE_MANIFEST_URL: &str =
    "https://github.com/thealternator89/stitch-rs/releases/latest/download/update-manifest.json";

/// Public Client ID of the Stitch GitHub OAuth App used for OAuth Device Flow authentication.
/// Safe to embed in a desktop binary (Device Flow requires no client secret).
/// Override at build time or runtime with `STITCH_GITHUB_CLIENT_ID`.
pub const GITHUB_OAUTH_CLIENT_ID: &str = "Ov23liB4gYo4T05c0JY2";

fn resolve_github_client_id_from(
    runtime: Option<&str>,
    build_time: Option<&str>,
    default_id: &str,
) -> Option<String> {
    runtime
        .into_iter()
        .chain(build_time)
        .chain(std::iter::once(default_id))
        .map(str::trim)
        .find(|s| !s.is_empty())
        .map(str::to_string)
}

/// Resolves the GitHub OAuth App Client ID using the following precedence:
/// 1. Runtime `STITCH_GITHUB_CLIENT_ID` environment variable
/// 2. Compile-time `STITCH_GITHUB_CLIENT_ID` environment variable
/// 3. `GITHUB_OAUTH_CLIENT_ID` constant
pub fn resolve_github_client_id() -> Option<String> {
    let runtime = std::env::var("STITCH_GITHUB_CLIENT_ID").ok();
    let build_time = option_env!("STITCH_GITHUB_CLIENT_ID");
    resolve_github_client_id_from(runtime.as_deref(), build_time, GITHUB_OAUTH_CLIENT_ID)
}

pub const STITCH_ATTRIBUTION: &str =
    "Stitch<sup>[^](https://github.com/thealternator89/stitch/#readme)</sup>";
pub const COPILOT_ATTRIBUTION: &str =
    "GitHub Copilot<sup>[^](https://github.com/features/copilot)</sup>";

pub fn get_attribution_statement(edited: bool) -> String {
    if edited {
        format!("> Assisted by {STITCH_ATTRIBUTION} and {COPILOT_ATTRIBUTION}.")
    } else {
        format!("> Generated with {STITCH_ATTRIBUTION} and {COPILOT_ATTRIBUTION}.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attribution_statement_reflects_edited_flag() {
        let generated = get_attribution_statement(false);
        assert!(generated.starts_with("> Generated with "));
        assert!(generated.contains(STITCH_ATTRIBUTION));
        assert!(generated.contains(COPILOT_ATTRIBUTION));

        let assisted = get_attribution_statement(true);
        assert!(assisted.starts_with("> Assisted by "));
        assert!(assisted.contains(STITCH_ATTRIBUTION));
        assert!(assisted.contains(COPILOT_ATTRIBUTION));
    }

    #[test]
    fn resolve_github_client_id_follows_precedence_and_trims() {
        assert_eq!(resolve_github_client_id_from(None, None, ""), None);
        assert_eq!(
            resolve_github_client_id_from(Some("  "), Some("\t"), "   "),
            None
        );
        assert_eq!(
            resolve_github_client_id_from(None, None, " Iv23liDefault "),
            Some("Iv23liDefault".to_string())
        );
        assert_eq!(
            resolve_github_client_id_from(Some("  "), Some(" Iv23liBuild "), "Iv23liDefault"),
            Some("Iv23liBuild".to_string())
        );
        assert_eq!(
            resolve_github_client_id_from(
                Some(" Iv23liRuntime "),
                Some("Iv23liBuild"),
                "Iv23liDefault"
            ),
            Some("Iv23liRuntime".to_string())
        );
    }
}
