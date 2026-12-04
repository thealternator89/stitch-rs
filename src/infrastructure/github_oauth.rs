use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex, watch};

use crate::infrastructure::constants::{APP_VERSION, resolve_github_client_id};
use crate::infrastructure::settings::SettingsStore;
use crate::types::GitHubOAuthToken;

const GITHUB_DEVICE_CODE_URL: &str = "https://github.com/login/device/code";
const GITHUB_ACCESS_TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
const DEVICE_CODE_GRANT_TYPE: &str = "urn:ietf:params:oauth:grant-type:device_code";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Response returned by GitHub's OAuth Device Flow initiation endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceCodeResponse {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    #[serde(default = "default_poll_interval")]
    pub interval: u64,
}

fn default_poll_interval() -> u64 {
    5
}

/// Errors returned while polling GitHub for Device Flow authorization completion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DevicePollError {
    Cancelled,
    Expired,
    AccessDenied,
    DeviceFlowDisabled,
    Other(String),
}

impl fmt::Display for DevicePollError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => f.write_str("GitHub sign-in was cancelled."),
            Self::Expired => {
                f.write_str("The GitHub device code expired. Click Login with GitHub to try again.")
            }
            Self::AccessDenied => {
                f.write_str("GitHub authorization was denied in the browser.")
            }
            Self::DeviceFlowDisabled => f.write_str(
                "Device Flow is not enabled for this GitHub OAuth App. Enable 'Device Flow' in the app's GitHub settings.",
            ),
            Self::Other(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for DevicePollError {}

/// Errors returned while refreshing an expiring GitHub OAuth token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefreshError {
    /// Permanent grant failure (token revoked or refresh token expired) — caller should clear stored token.
    InvalidGrant(String),
    /// Network, timeout, or server error — caller should preserve stored token and fall back.
    Transient(String),
}

impl fmt::Display for RefreshError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGrant(msg) | Self::Transient(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for RefreshError {}

#[derive(Debug, Deserialize)]
struct RawDeviceCodeResponse {
    device_code: Option<String>,
    user_code: Option<String>,
    verification_uri: Option<String>,
    expires_in: Option<u64>,
    interval: Option<u64>,
    error: Option<String>,
    error_description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawAccessTokenResponse {
    access_token: Option<String>,
    token_type: Option<String>,
    scope: Option<String>,
    expires_in: Option<i64>,
    refresh_token: Option<String>,
    refresh_token_expires_in: Option<i64>,
    error: Option<String>,
    error_description: Option<String>,
    interval: Option<u64>,
}

enum PollStepOutcome {
    Token(GitHubOAuthToken),
    Pending,
    SlowDown(Option<u64>),
    Terminal(DevicePollError),
}

pub(crate) fn encode_device_code_body(client_id: &str, scope: Option<&str>) -> String {
    let mut serializer = url::form_urlencoded::Serializer::new(String::new());
    serializer.append_pair("client_id", client_id.trim());
    if let Some(scope) = scope.map(str::trim).filter(|s| !s.is_empty()) {
        serializer.append_pair("scope", scope);
    }
    serializer.finish()
}

pub(crate) fn encode_device_poll_body(client_id: &str, device_code: &str) -> String {
    let mut serializer = url::form_urlencoded::Serializer::new(String::new());
    serializer.append_pair("client_id", client_id.trim());
    serializer.append_pair("device_code", device_code);
    serializer.append_pair("grant_type", DEVICE_CODE_GRANT_TYPE);
    serializer.finish()
}

pub(crate) fn encode_refresh_body(client_id: &str, refresh_token: &str) -> String {
    let mut serializer = url::form_urlencoded::Serializer::new(String::new());
    serializer.append_pair("client_id", client_id.trim());
    serializer.append_pair("grant_type", "refresh_token");
    serializer.append_pair("refresh_token", refresh_token);
    serializer.finish()
}

fn parse_oauth_token_fields(
    raw: RawAccessTokenResponse,
    now: DateTime<Utc>,
) -> Option<GitHubOAuthToken> {
    let access_token = raw
        .access_token
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())?;

    let token_type = raw
        .token_type
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let scope = raw
        .scope
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let expires_at = raw
        .expires_in
        .filter(|&secs| secs > 0)
        .map(|secs| now + chrono::Duration::seconds(secs));
    let refresh_token = raw
        .refresh_token
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let refresh_token_expires_at = raw
        .refresh_token_expires_in
        .filter(|&secs| secs > 0)
        .map(|secs| now + chrono::Duration::seconds(secs));

    Some(GitHubOAuthToken {
        access_token,
        token_type,
        scope,
        expires_at,
        refresh_token,
        refresh_token_expires_at,
    })
}

fn parse_token_poll_response(body: &str, now: DateTime<Utc>) -> Result<PollStepOutcome, String> {
    let raw: RawAccessTokenResponse =
        serde_json::from_str(body).map_err(|err| format!("Invalid JSON from GitHub: {err}"))?;

    if let Some(token) = parse_oauth_token_fields(
        RawAccessTokenResponse {
            access_token: raw.access_token,
            token_type: raw.token_type,
            scope: raw.scope,
            expires_in: raw.expires_in,
            refresh_token: raw.refresh_token,
            refresh_token_expires_in: raw.refresh_token_expires_in,
            error: None,
            error_description: None,
            interval: None,
        },
        now,
    ) {
        return Ok(PollStepOutcome::Token(token));
    }

    match raw.error.as_deref() {
        Some("authorization_pending") => Ok(PollStepOutcome::Pending),
        Some("slow_down") => Ok(PollStepOutcome::SlowDown(raw.interval)),
        Some("expired_token") => Ok(PollStepOutcome::Terminal(DevicePollError::Expired)),
        Some("access_denied") => Ok(PollStepOutcome::Terminal(DevicePollError::AccessDenied)),
        Some("device_flow_disabled") => Ok(PollStepOutcome::Terminal(
            DevicePollError::DeviceFlowDisabled,
        )),
        Some(code) => {
            let detail = raw
                .error_description
                .filter(|d| !d.trim().is_empty())
                .unwrap_or_else(|| format!("GitHub OAuth error: {code}"));
            Ok(PollStepOutcome::Terminal(DevicePollError::Other(detail)))
        }
        None => Err("GitHub OAuth response missing both access_token and error.".to_string()),
    }
}

fn parse_refresh_response(
    body: &str,
    now: DateTime<Utc>,
) -> Result<GitHubOAuthToken, RefreshError> {
    let raw: RawAccessTokenResponse = serde_json::from_str(body)
        .map_err(|err| RefreshError::Transient(format!("Invalid JSON from GitHub: {err}")))?;

    let error_code = raw.error.clone();
    let error_description = raw.error_description.clone();

    if let Some(token) = parse_oauth_token_fields(raw, now) {
        return Ok(token);
    }

    match error_code.as_deref() {
        Some(
            code @ ("bad_refresh_token"
            | "invalid_grant"
            | "incorrect_client_credentials"
            | "unsupported_grant_type"),
        ) => {
            let detail = error_description
                .filter(|d| !d.trim().is_empty())
                .unwrap_or_else(|| format!("GitHub token refresh rejected ({code})"));
            Err(RefreshError::InvalidGrant(detail))
        }
        Some(code) => {
            let detail = error_description
                .filter(|d| !d.trim().is_empty())
                .unwrap_or_else(|| format!("GitHub token refresh failed ({code})"));
            Err(RefreshError::Transient(detail))
        }
        None => Err(RefreshError::Transient(
            "GitHub token refresh response missing access_token.".to_string(),
        )),
    }
}

/// HTTP client for GitHub's secretless OAuth 2.0 Device Flow and token refresh endpoints.
#[derive(Clone)]
pub struct GitHubOAuthClient {
    http: reqwest::Client,
    device_code_url: String,
    access_token_url: String,
}

impl Default for GitHubOAuthClient {
    fn default() -> Self {
        Self::new()
    }
}

impl GitHubOAuthClient {
    pub fn new() -> Self {
        Self::with_endpoints(GITHUB_DEVICE_CODE_URL, GITHUB_ACCESS_TOKEN_URL)
    }

    pub fn with_endpoints(
        device_code_url: impl Into<String>,
        access_token_url: impl Into<String>,
    ) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(format!("Stitch/{APP_VERSION}"))
            .timeout(REQUEST_TIMEOUT)
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            http,
            device_code_url: device_code_url.into(),
            access_token_url: access_token_url.into(),
        }
    }

    /// Initiates GitHub OAuth Device Flow (`POST /login/device/code`) without a `client_secret`.
    pub async fn request_device_code(
        &self,
        client_id: &str,
        scope: Option<&str>,
    ) -> anyhow::Result<DeviceCodeResponse> {
        let client_id = client_id.trim();
        if client_id.is_empty() {
            anyhow::bail!("GitHub OAuth Client ID is empty.");
        }

        let body = encode_device_code_body(client_id, scope);
        let response = self
            .http
            .post(&self.device_code_url)
            .header(reqwest::header::ACCEPT, "application/json")
            .header(
                reqwest::header::CONTENT_TYPE,
                "application/x-www-form-urlencoded",
            )
            .body(body)
            .send()
            .await
            .map_err(|err| {
                anyhow::anyhow!("Failed to contact GitHub Device Flow endpoint: {err}")
            })?;

        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|err| anyhow::anyhow!("Failed to read GitHub Device Flow response: {err}"))?;

        if !status.is_success() {
            if let Ok(raw) = serde_json::from_str::<RawDeviceCodeResponse>(&text)
                && let Some(err_code) = raw.error.as_deref()
            {
                return Err(anyhow::anyhow!(format_device_code_error(
                    err_code,
                    raw.error_description.as_deref(),
                )));
            }
            anyhow::bail!("GitHub Device Flow request failed with HTTP {status}: {text}");
        }

        let raw: RawDeviceCodeResponse = serde_json::from_str(&text)
            .map_err(|err| anyhow::anyhow!("Invalid JSON from GitHub Device Flow: {err}"))?;

        if let Some(err_code) = raw.error.as_deref() {
            anyhow::bail!(format_device_code_error(
                err_code,
                raw.error_description.as_deref(),
            ));
        }

        let device_code = raw
            .device_code
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| anyhow::anyhow!("GitHub Device Flow response missing device_code"))?;
        let user_code = raw
            .user_code
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| anyhow::anyhow!("GitHub Device Flow response missing user_code"))?;
        let verification_uri = raw
            .verification_uri
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "https://github.com/login/device".to_string());
        let expires_in = raw.expires_in.unwrap_or(900).max(1);
        let interval = raw.interval.filter(|&i| i > 0).unwrap_or(5);

        Ok(DeviceCodeResponse {
            device_code,
            user_code,
            verification_uri,
            expires_in,
            interval,
        })
    }

    /// Polls `POST /login/oauth/access_token` until the user authorizes, the code expires, or cancelled.
    pub async fn poll_for_token(
        &self,
        client_id: &str,
        device: &DeviceCodeResponse,
        mut cancel_rx: watch::Receiver<bool>,
    ) -> Result<GitHubOAuthToken, DevicePollError> {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(device.expires_in.max(1));
        let mut poll_interval = Duration::from_secs(device.interval.max(1));
        let form_body = encode_device_poll_body(client_id, &device.device_code);

        loop {
            if *cancel_rx.borrow() {
                return Err(DevicePollError::Cancelled);
            }
            if tokio::time::Instant::now() >= deadline {
                return Err(DevicePollError::Expired);
            }

            tokio::select! {
                biased;
                res = cancel_rx.changed() => {
                    if res.is_err() || *cancel_rx.borrow() {
                        return Err(DevicePollError::Cancelled);
                    }
                }
                () = tokio::time::sleep(poll_interval) => {}
            }

            if *cancel_rx.borrow() {
                return Err(DevicePollError::Cancelled);
            }

            let response = self
                .http
                .post(&self.access_token_url)
                .header(reqwest::header::ACCEPT, "application/json")
                .header(
                    reqwest::header::CONTENT_TYPE,
                    "application/x-www-form-urlencoded",
                )
                .body(form_body.clone())
                .send()
                .await
                .map_err(|err| {
                    DevicePollError::Other(format!("GitHub token poll request failed: {err}"))
                })?;

            let status = response.status();
            let text = response.text().await.map_err(|err| {
                DevicePollError::Other(format!("Failed to read GitHub token response: {err}"))
            })?;

            if !status.is_success()
                && serde_json::from_str::<RawAccessTokenResponse>(&text).is_err()
            {
                return Err(DevicePollError::Other(format!(
                    "GitHub token endpoint returned HTTP {status}: {text}"
                )));
            }

            match parse_token_poll_response(&text, Utc::now()) {
                Ok(PollStepOutcome::Token(token)) => return Ok(token),
                Ok(PollStepOutcome::Pending) => continue,
                Ok(PollStepOutcome::SlowDown(next_secs)) => {
                    let next = next_secs
                        .filter(|&s| s > 0)
                        .unwrap_or_else(|| poll_interval.as_secs().saturating_add(5));
                    poll_interval = Duration::from_secs(next.max(1));
                }
                Ok(PollStepOutcome::Terminal(err)) => return Err(err),
                Err(msg) => return Err(DevicePollError::Other(msg)),
            }
        }
    }

    /// Refreshes an expiring Device Flow token without a `client_secret`.
    pub async fn refresh_token(
        &self,
        client_id: &str,
        refresh_token: &str,
    ) -> Result<GitHubOAuthToken, RefreshError> {
        let client_id = client_id.trim();
        if client_id.is_empty() {
            return Err(RefreshError::Transient(
                "GitHub OAuth Client ID is not configured.".to_string(),
            ));
        }

        let body = encode_refresh_body(client_id, refresh_token);
        let response = self
            .http
            .post(&self.access_token_url)
            .header(reqwest::header::ACCEPT, "application/json")
            .header(
                reqwest::header::CONTENT_TYPE,
                "application/x-www-form-urlencoded",
            )
            .body(body)
            .send()
            .await
            .map_err(|err| {
                RefreshError::Transient(format!("GitHub token refresh request failed: {err}"))
            })?;

        let status = response.status();
        let text = response.text().await.map_err(|err| {
            RefreshError::Transient(format!("Failed to read GitHub refresh response: {err}"))
        })?;

        if !status.is_success() && serde_json::from_str::<RawAccessTokenResponse>(&text).is_err() {
            return Err(RefreshError::Transient(format!(
                "GitHub token refresh failed with HTTP {status}: {text}"
            )));
        }

        parse_refresh_response(&text, Utc::now())
    }
}

fn format_device_code_error(code: &str, description: Option<&str>) -> String {
    match code {
        "device_flow_disabled" => {
            "Device Flow is not enabled for this GitHub OAuth App. Enable 'Device Flow' in the app's GitHub settings.".to_string()
        }
        "incorrect_client_credentials" | "not_found" => {
            "GitHub rejected the configured Client ID. Verify GITHUB_OAUTH_CLIENT_ID / STITCH_GITHUB_CLIENT_ID.".to_string()
        }
        _ => description
            .map(str::trim)
            .filter(|d| !d.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("GitHub Device Flow error: {code}")),
    }
}

/// Shared coordinator for GitHub OAuth token storage and single-flight token refresh.
pub struct GitHubAuthService {
    settings_store: Arc<SettingsStore>,
    oauth_client: GitHubOAuthClient,
    refresh_lock: Mutex<()>,
}

impl GitHubAuthService {
    pub fn new(settings_store: Arc<SettingsStore>) -> Self {
        Self {
            settings_store,
            oauth_client: GitHubOAuthClient::new(),
            refresh_lock: Mutex::new(()),
        }
    }

    pub fn oauth_client(&self) -> &GitHubOAuthClient {
        &self.oauth_client
    }

    pub fn load_token(&self) -> anyhow::Result<Option<GitHubOAuthToken>> {
        self.settings_store.load_github_oauth_token()
    }

    pub fn save_token(&self, token: &GitHubOAuthToken) -> anyhow::Result<()> {
        self.settings_store.save_github_oauth_token(token)
    }

    pub fn clear_token(&self) -> anyhow::Result<()> {
        self.settings_store.clear_github_oauth_token()
    }

    pub fn has_stored_token(&self) -> bool {
        self.load_token().ok().flatten().is_some()
    }

    /// Performs a single-flight refresh of the stored GitHub OAuth token.
    ///
    /// If another caller already rotated `expected_access_token`, returns the newly persisted token
    /// without issuing a duplicate refresh request. Permanent grant rejections clear the stored
    /// token from the OS Keychain; transient failures leave it untouched.
    pub async fn refresh_stored_token(
        &self,
        expected_access_token: &str,
    ) -> Result<GitHubOAuthToken, RefreshError> {
        let _guard = self.refresh_lock.lock().await;

        let stored = self
            .settings_store
            .load_github_oauth_token()
            .map_err(|err| {
                RefreshError::Transient(format!("Failed to load stored GitHub OAuth token: {err}"))
            })?;

        let Some(current) = stored else {
            return Err(RefreshError::InvalidGrant(
                "No stored GitHub OAuth token found in OS Keychain.".to_string(),
            ));
        };

        if current.access_token != expected_access_token && !current.needs_refresh(Utc::now()) {
            return Ok(current);
        }

        let Some(refresh_tok) = current
            .refresh_token
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        else {
            return Err(RefreshError::InvalidGrant(
                "Stored GitHub OAuth token has no refresh token.".to_string(),
            ));
        };

        let Some(client_id) = resolve_github_client_id() else {
            return Err(RefreshError::Transient(
                "GitHub OAuth Client ID is not configured.".to_string(),
            ));
        };

        match self
            .oauth_client
            .refresh_token(&client_id, refresh_tok)
            .await
        {
            Ok(new_token) => {
                if let Err(err) = self.settings_store.save_github_oauth_token(&new_token) {
                    eprintln!("Warning: failed to persist refreshed GitHub OAuth token: {err}");
                }
                Ok(new_token)
            }
            Err(RefreshError::InvalidGrant(msg)) => {
                if let Err(err) = self.settings_store.clear_github_oauth_token() {
                    eprintln!("Warning: failed to clear invalid GitHub OAuth token: {err}");
                }
                Err(RefreshError::InvalidGrant(msg))
            }
            Err(RefreshError::Transient(msg)) => Err(RefreshError::Transient(msg)),
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::Duration as ChronoDuration;

    use super::*;

    #[test]
    fn form_encoders_include_expected_fields_and_never_send_client_secret() {
        let device_body_no_scope = encode_device_code_body(" Iv23liTest ", None);
        assert_eq!(device_body_no_scope, "client_id=Iv23liTest");
        assert!(!device_body_no_scope.contains("client_secret"));

        let device_body_with_scope = encode_device_code_body("Iv23liTest", Some("repo read:user"));
        assert_eq!(
            device_body_with_scope,
            "client_id=Iv23liTest&scope=repo+read%3Auser"
        );
        assert!(!device_body_with_scope.contains("client_secret"));

        let poll_body = encode_device_poll_body("Iv23liTest", "dev_code_123");
        assert_eq!(
            poll_body,
            "client_id=Iv23liTest&device_code=dev_code_123&grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code"
        );
        assert!(!poll_body.contains("client_secret"));

        let refresh_body = encode_refresh_body("Iv23liTest", "ghr_ref_999");
        assert_eq!(
            refresh_body,
            "client_id=Iv23liTest&grant_type=refresh_token&refresh_token=ghr_ref_999"
        );
        assert!(!refresh_body.contains("client_secret"));
    }

    #[test]
    fn parse_token_poll_response_handles_non_expiring_and_expiring_tokens() {
        let now = Utc::now();

        let non_expiring_json = r#"{
            "access_token": "gho_abc123",
            "token_type": "bearer",
            "scope": "read:user"
        }"#;
        match parse_token_poll_response(non_expiring_json, now).expect("valid parse") {
            PollStepOutcome::Token(tok) => {
                assert_eq!(tok.access_token, "gho_abc123");
                assert_eq!(tok.token_type.as_deref(), Some("bearer"));
                assert_eq!(tok.scope.as_deref(), Some("read:user"));
                assert_eq!(tok.expires_at, None);
                assert_eq!(tok.refresh_token, None);
            }
            _ => panic!("expected Token"),
        }

        let expiring_json = r#"{
            "access_token": "ghu_xyz789",
            "expires_in": 28800,
            "refresh_token": "ghr_refresh_1",
            "refresh_token_expires_in": 15811200,
            "token_type": "bearer",
            "scope": ""
        }"#;
        match parse_token_poll_response(expiring_json, now).expect("valid parse") {
            PollStepOutcome::Token(tok) => {
                assert_eq!(tok.access_token, "ghu_xyz789");
                assert_eq!(tok.scope, None);
                assert_eq!(tok.expires_at, Some(now + ChronoDuration::seconds(28800)));
                assert_eq!(tok.refresh_token.as_deref(), Some("ghr_refresh_1"));
                assert_eq!(
                    tok.refresh_token_expires_at,
                    Some(now + ChronoDuration::seconds(15811200))
                );
            }
            _ => panic!("expected Token"),
        }
    }

    #[test]
    fn parse_token_poll_response_handles_pending_slow_down_and_terminal_errors() {
        let now = Utc::now();

        assert!(matches!(
            parse_token_poll_response(r#"{"error":"authorization_pending"}"#, now)
                .expect("pending"),
            PollStepOutcome::Pending
        ));

        match parse_token_poll_response(r#"{"error":"slow_down","interval":12}"#, now)
            .expect("slow_down")
        {
            PollStepOutcome::SlowDown(Some(12)) => {}
            _ => panic!("expected SlowDown(Some(12))"),
        }

        assert!(matches!(
            parse_token_poll_response(r#"{"error":"slow_down"}"#, now).expect("slow_down"),
            PollStepOutcome::SlowDown(None)
        ));

        assert!(matches!(
            parse_token_poll_response(r#"{"error":"expired_token"}"#, now).expect("expired"),
            PollStepOutcome::Terminal(DevicePollError::Expired)
        ));

        assert!(matches!(
            parse_token_poll_response(r#"{"error":"access_denied"}"#, now).expect("denied"),
            PollStepOutcome::Terminal(DevicePollError::AccessDenied)
        ));

        assert!(matches!(
            parse_token_poll_response(r#"{"error":"device_flow_disabled"}"#, now)
                .expect("disabled"),
            PollStepOutcome::Terminal(DevicePollError::DeviceFlowDisabled)
        ));
    }

    #[test]
    fn parse_refresh_response_distinguishes_invalid_grant_and_transient_errors() {
        let now = Utc::now();

        assert!(matches!(
            parse_refresh_response(r#"{"error":"bad_refresh_token"}"#, now),
            Err(RefreshError::InvalidGrant(_))
        ));
        assert!(matches!(
            parse_refresh_response(r#"{"error":"invalid_grant"}"#, now),
            Err(RefreshError::InvalidGrant(_))
        ));
        assert!(matches!(
            parse_refresh_response(r#"{"error":"temporarily_unavailable"}"#, now),
            Err(RefreshError::Transient(_))
        ));
    }

    #[tokio::test]
    async fn poll_for_token_returns_cancelled_immediately_when_signalled() {
        let client = GitHubOAuthClient::new();
        let device = DeviceCodeResponse {
            device_code: "dev_1".to_string(),
            user_code: "ABCD-EFGH".to_string(),
            verification_uri: "https://github.com/login/device".to_string(),
            expires_in: 600,
            interval: 5,
        };
        let (tx, rx) = watch::channel(true);
        let res = client.poll_for_token("Iv23liTest", &device, rx).await;
        drop(tx);
        assert_eq!(res, Err(DevicePollError::Cancelled));
    }
}
