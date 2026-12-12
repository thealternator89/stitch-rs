pub mod tools;

use std::collections::HashMap;
use std::io::Write as _;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use chrono::Utc;
use github_copilot_sdk::session::Session;
use github_copilot_sdk::session_events::{
    AssistantMessageData, AssistantMessageDeltaData, AssistantUsageData, SessionErrorData,
    ToolExecutionCompleteData, ToolExecutionStartData,
};
use github_copilot_sdk::subscription::RecvErrorKind;
use github_copilot_sdk::types::{SessionConfig, Tool, WorkingDirectoryTrust};
use github_copilot_sdk::{CliProgram, Client, ClientInfo, ClientOptions};
use tokio::sync::{Mutex, watch};

use crate::infrastructure::constants::APP_VERSION;
use crate::infrastructure::github_oauth::{GitHubAuthService, RefreshError};
use crate::infrastructure::settings::default_data_local_dir;
use crate::types::{
    CopilotAuthInfo, CopilotAuthSource, CopilotModelInfo, CopilotUsage, GitHubOAuthToken,
};

pub use tools::{
    create_report_intent_tool, create_request_documentation_tool,
    create_view_existing_comments_tool, format_tool_complete, format_tool_start,
    parse_resilient_jsonl,
};

const DEFAULT_TIMEOUT_MS: u64 = 180_000;
const BUNDLED_RUNTIME_DIR_NAME: &str = "copilot-runtime";
#[cfg(windows)]
const RUNTIME_WRAPPER_NAME: &str = "copilot-runtime.exe";
#[cfg(not(windows))]
const RUNTIME_WRAPPER_NAME: &str = "copilot-runtime";
const RUNTIME_NODE_NAME: &str = "runtime.node";

/// Locates a packaged Copilot runtime adjacent to the running executable
/// (`<exe_dir>/copilot-runtime/copilot-runtime[.exe]` + sibling `runtime.node`),
/// returning `None` when absent so the SDK falls back to `CliProgram::Resolve`.
fn resolve_packaged_runtime_near_exe(exe_path: &Path) -> Option<PathBuf> {
    let runtime_dir = exe_path.parent()?.join(BUNDLED_RUNTIME_DIR_NAME);
    let wrapper = runtime_dir.join(RUNTIME_WRAPPER_NAME);
    let runtime_node = runtime_dir.join(RUNTIME_NODE_NAME);
    if wrapper.is_file() && runtime_node.is_file() {
        Some(wrapper)
    } else {
        None
    }
}

struct ManagedClient {
    token: Option<String>,
    client: Client,
}

/// Owns a Copilot SDK [`Session`] together with its isolated per-session config directory,
/// removing the temporary directory on [`ManagedSession::close`] or [`Drop`].
pub struct ManagedSession {
    session: Session,
    config_dir: Option<PathBuf>,
}

impl ManagedSession {
    pub async fn close(mut self) {
        let _ = self.session.disconnect().await;
        if let Some(dir) = self.config_dir.take() {
            let _ = tokio::fs::remove_dir_all(&dir).await;
        }
    }
}

impl Deref for ManagedSession {
    type Target = Session;

    fn deref(&self) -> &Self::Target {
        &self.session
    }
}

impl Drop for ManagedSession {
    fn drop(&mut self) {
        if let Some(dir) = self.config_dir.take() {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

fn allocate_session_config_dir(sessions_root: &Path, seq: u64) -> PathBuf {
    sessions_root.join(format!("session-{}-{seq}", std::process::id()))
}

fn cleanup_stale_session_dirs(sessions_root: &Path, current_pid: u32) {
    let Ok(entries) = std::fs::read_dir(sessions_root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = entry.file_name().into_string().ok() else {
            continue;
        };
        let Some(rest) = name.strip_prefix("session-") else {
            continue;
        };
        let pid = rest
            .split('-')
            .next()
            .and_then(|s| s.parse::<u32>().ok());
        if pid != Some(current_pid) {
            let _ = std::fs::remove_dir_all(&path);
        }
    }
}

fn build_session_config(opts: SessionOptions, config_dir: PathBuf) -> SessionConfig {
    let mut config = SessionConfig::default()
        .with_streaming(opts.streaming)
        .with_model(resolve_session_model(opts.model.as_deref()))
        .with_config_directory(config_dir)
        .with_enable_session_store(false)
        .approve_all_permissions();

    if let Some(dir) = opts.working_directory {
        config = config
            .with_working_directory(dir)
            .with_trust_working_directory(WorkingDirectoryTrust::Session);
    }

    if !opts.tools.is_empty() {
        config = config.with_tools(opts.tools);
    }

    if let Some(allowed) = opts.available_tools {
        config = config.with_available_tools(allowed);
    }

    config
}

/// Configuration for creating a Copilot agent session.
pub struct SessionOptions {
    pub model: Option<String>,
    pub working_directory: Option<PathBuf>,
    pub tools: Vec<Tool>,
    pub available_tools: Option<Vec<String>>,
    pub streaming: bool,
    #[allow(dead_code)]
    pub label: String,
}

/// Live stream item produced while collecting a Copilot turn.
#[derive(Debug, Clone)]
pub enum StreamEvent {
    Status(String),
    JsonLine(String),
}

/// Failure reason returned from `CopilotService::send_and_collect_stream`.
#[derive(Debug)]
pub enum StreamError {
    Timeout(Duration),
    Cancelled,
    Other(anyhow::Error),
}

type ActiveTurnCancelSlot = Arc<std::sync::Mutex<Option<(u64, watch::Sender<bool>)>>>;

/// Tracks the active turn's cancellation channel so a single turn can be aborted
/// without disconnecting the underlying Copilot session.
#[derive(Clone, Default)]
pub struct TurnCancelSlot {
    next_turn_id: Arc<AtomicU64>,
    active: ActiveTurnCancelSlot,
}

/// RAII guard that clears a `TurnCancelSlot` when the owning turn finishes,
/// provided a newer turn has not already replaced it.
pub struct TurnCancelGuard {
    slot: ActiveTurnCancelSlot,
    turn_id: u64,
}

impl TurnCancelSlot {
    /// Registers a new turn and returns its cancellation receiver plus an RAII guard.
    pub fn begin_turn(&self) -> (watch::Receiver<bool>, TurnCancelGuard) {
        let turn_id = self.next_turn_id.fetch_add(1, Ordering::Relaxed) + 1;
        let (tx, rx) = watch::channel(false);
        if let Ok(mut guard) = self.active.lock() {
            if let Some((_, prev_tx)) = guard.take() {
                let _ = prev_tx.send(true);
            }
            *guard = Some((turn_id, tx));
        }
        (
            rx,
            TurnCancelGuard {
                slot: Arc::clone(&self.active),
                turn_id,
            },
        )
    }

    /// Signals cancellation for the currently active turn, returning `true` if one was active.
    pub fn cancel_current(&self) -> bool {
        if let Ok(guard) = self.active.lock()
            && let Some((_, tx)) = guard.as_ref()
        {
            let _ = tx.send(true);
            return true;
        }
        false
    }
}

impl Drop for TurnCancelGuard {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.slot.lock()
            && guard.as_ref().is_some_and(|(id, _)| *id == self.turn_id)
        {
            *guard = None;
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
enum ActiveAuth {
    GitHubOAuth(GitHubOAuthToken),
    ImplicitCli,
}

/// Manages the Copilot SDK client lifecycle, auth checks, cached model discovery, and streaming sessions.
pub struct CopilotService {
    github_auth: Arc<GitHubAuthService>,
    active_auth: Mutex<Option<ActiveAuth>>,
    client_slot: Mutex<Option<ManagedClient>>,
    cached_models: Mutex<Option<(Option<String>, Vec<CopilotModelInfo>)>>,
    isolated_home_dir: PathBuf,
    sessions_root_dir: PathBuf,
    session_dir_seq: AtomicU64,
}

impl CopilotService {
    pub fn new(github_auth: Arc<GitHubAuthService>) -> Self {
        let data_dir = default_data_local_dir();
        let isolated_home_dir = data_dir.join("copilot-home");
        let sessions_root_dir = data_dir.join("copilot-sessions");
        cleanup_stale_session_dirs(&sessions_root_dir, std::process::id());
        Self {
            github_auth,
            active_auth: Mutex::new(None),
            client_slot: Mutex::new(None),
            cached_models: Mutex::new(None),
            isolated_home_dir,
            sessions_root_dir,
            session_dir_seq: AtomicU64::new(0),
        }
    }

    fn normalize_token(token: Option<String>) -> Option<String> {
        token
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
    }

    fn build_client_options(token: Option<&str>, isolated_home: Option<&Path>) -> ClientOptions {
        let mut options = ClientOptions::new().with_client_info(
            ClientInfo::new()
                .with_application_name("Stitch")
                .with_application_version(APP_VERSION),
        );

        let has_explicit_cli_env =
            std::env::var_os("COPILOT_CLI_PATH").is_some_and(|value| !value.is_empty());
        if !has_explicit_cli_env
            && let Some(program) = std::env::current_exe()
                .ok()
                .as_deref()
                .and_then(resolve_packaged_runtime_near_exe)
        {
            options = options.with_program(CliProgram::Path(program));
        }

        if let Some(tok) = token.map(str::trim).filter(|t| !t.is_empty()) {
            options = options
                .with_github_token(tok)
                .with_use_logged_in_user(false);
            if let Some(home) = isolated_home {
                let _ = std::fs::create_dir_all(home);
                options = options.with_base_directory(home.to_path_buf());
            }
        }

        options
    }

    async fn ensure_client(&self, token: Option<String>) -> anyhow::Result<Client> {
        let old_client = {
            let mut guard = self.client_slot.lock().await;
            let token_changed = guard
                .as_ref()
                .is_some_and(|existing| existing.token != token);
            if token_changed { guard.take() } else { None }
        };

        if let Some(old) = old_client {
            let _ = old.client.stop().await;
        }

        let mut guard = self.client_slot.lock().await;
        if let Some(existing) = guard.as_ref()
            && existing.token == token
        {
            return Ok(existing.client.clone());
        }

        let options =
            Self::build_client_options(token.as_deref(), Some(&self.isolated_home_dir));
        let client = Client::start(options).await.map_err(|err| {
            anyhow::anyhow!(
                "Failed to start GitHub Copilot runtime: {err}. Ensure the Copilot CLI is available or configured."
            )
        })?;

        *guard = Some(ManagedClient {
            token,
            client: client.clone(),
        });

        Ok(client)
    }

    async fn reset_client(&self) {
        let old = {
            let mut guard = self.client_slot.lock().await;
            guard.take()
        };
        if let Some(stale) = old {
            let _ = stale.client.stop().await;
        }
    }

    async fn probe_auth(&self, token: Option<String>) -> anyhow::Result<CopilotAuthInfo> {
        let normalized_token = Self::normalize_token(token);
        let client = self.ensure_client(normalized_token).await?;

        let auth = match client.get_auth_status().await {
            Ok(auth) => auth,
            Err(err) => {
                self.reset_client().await;
                return Err(anyhow::anyhow!("Copilot auth check failed: {err}"));
            }
        };

        let status = client.get_status().await.ok();

        Ok(CopilotAuthInfo {
            is_authenticated: auth.is_authenticated,
            auth_source: None,
            login: auth.login,
            auth_type: auth.auth_type,
            host: auth.host,
            status_message: auth.status_message,
            cli_version: status.as_ref().map(|s| s.version.clone()),
            protocol_version: status.as_ref().map(|s| s.protocol_version.to_string()),
        })
    }

    /// Resolves Copilot authentication in precedence order:
    /// 1. Stored GitHub OAuth token in OS Keychain (with automatic refresh if needed)
    /// 2. Implicit `gh` / `copilot` CLI authentication
    pub async fn resolve_and_check_auth(&self) -> anyhow::Result<CopilotAuthInfo> {
        let stored_oauth = match self.github_auth.load_token() {
            Ok(tok) => tok,
            Err(err) => {
                eprintln!("Warning: failed to read GitHub OAuth token from OS Keychain: {err}");
                None
            }
        };

        let (active, result) = resolve_auth_chain(
            stored_oauth,
            Utc::now(),
            |token| self.probe_auth(token),
            |access_token| async move { self.github_auth.refresh_stored_token(&access_token).await },
            || self.reset_client(),
        )
        .await;

        *self.active_auth.lock().await = active;
        result
    }

    async fn resolve_active_token(&self) -> Option<String> {
        let current = self.active_auth.lock().await.clone();
        match current {
            Some(ActiveAuth::GitHubOAuth(tok)) => {
                if tok.needs_refresh(Utc::now()) && tok.can_refresh(Utc::now()) {
                    match self
                        .github_auth
                        .refresh_stored_token(&tok.access_token)
                        .await
                    {
                        Ok(new_tok) => {
                            *self.active_auth.lock().await =
                                Some(ActiveAuth::GitHubOAuth(new_tok.clone()));
                            return Some(new_tok.access_token);
                        }
                        Err(err) => {
                            eprintln!(
                                "Warning: mid-session GitHub OAuth refresh failed ({err}); continuing with current token."
                            );
                        }
                    }
                }
                Some(tok.access_token)
            }
            Some(ActiveAuth::ImplicitCli) => None,
            None => self
                .github_auth
                .load_token()
                .ok()
                .flatten()
                .map(|t| t.access_token),
        }
    }

    /// Clears the stored GitHub OAuth token and resets the cached Copilot client/models.
    pub async fn sign_out_github(&self) -> anyhow::Result<()> {
        self.github_auth.clear_token()?;
        self.invalidate_cache().await;
        Ok(())
    }

    /// Lists available Copilot models, caching results per active token unless `force_refresh` is true.
    pub async fn list_models(&self, force_refresh: bool) -> anyhow::Result<Vec<CopilotModelInfo>> {
        let normalized_token = Self::normalize_token(self.resolve_active_token().await);

        if !force_refresh {
            let cache = self.cached_models.lock().await;
            if let Some((cached_token, models)) = cache.as_ref()
                && cached_token == &normalized_token
            {
                return Ok(models.clone());
            }
        }

        let client = self.ensure_client(normalized_token.clone()).await?;

        let raw_models = if force_refresh {
            client.rpc().models().list().await.map(|res| res.models)
        } else {
            client.list_models().await
        };

        let raw_models = match raw_models {
            Ok(models) => models,
            Err(err) => {
                self.reset_client().await;
                return Err(anyhow::anyhow!("Failed to list Copilot models: {err}"));
            }
        };

        let models: Vec<CopilotModelInfo> = raw_models
            .into_iter()
            .map(|m| CopilotModelInfo {
                id: m.id,
                name: m.name,
                billing_multiplier: m.billing.and_then(|b| b.multiplier),
            })
            .collect();

        let mut cache = self.cached_models.lock().await;
        *cache = Some((normalized_token, models.clone()));

        Ok(models)
    }

    /// Creates a configured Copilot session with streaming enabled and an isolated config directory.
    pub async fn create_session(&self, opts: SessionOptions) -> anyhow::Result<ManagedSession> {
        let normalized_token = Self::normalize_token(self.resolve_active_token().await);
        let client = self.ensure_client(normalized_token).await?;

        let seq = self.session_dir_seq.fetch_add(1, Ordering::Relaxed) + 1;
        let session_config_dir = allocate_session_config_dir(&self.sessions_root_dir, seq);
        tokio::fs::create_dir_all(&session_config_dir)
            .await
            .map_err(|e| {
                anyhow::anyhow!(
                    "Failed to create isolated Copilot session directory {}: {e}",
                    session_config_dir.display()
                )
            })?;

        let config = build_session_config(opts, session_config_dir.clone());

        match client.create_session(config).await {
            Ok(session) => Ok(ManagedSession {
                session,
                config_dir: Some(session_config_dir),
            }),
            Err(err) => {
                let _ = tokio::fs::remove_dir_all(&session_config_dir).await;
                self.reset_client().await;
                Err(anyhow::anyhow!("Failed to create Copilot session: {err}"))
            }
        }
    }

    /// Sends a prompt to an active Copilot session and streams status updates and JSONL lines
    /// until `session.idle`, error, cancellation, or inactivity timeout (paused while tools execute).
    pub async fn send_and_collect_stream<F>(
        session: &Session,
        prompt: &str,
        cancel_rx: watch::Receiver<bool>,
        mut on_event: F,
    ) -> Result<CopilotUsage, StreamError>
    where
        F: FnMut(StreamEvent) + Send,
    {
        let mut buffer = String::new();
        let mut received_deltas = false;

        let (last_assistant_message, usage) =
            collect_session_turn(session, prompt, cancel_rx, |chunk| match chunk {
                TurnChunk::Delta(delta) => {
                    received_deltas = true;
                    buffer.push_str(&delta);
                    buffer = parse_resilient_jsonl(&buffer, |line| {
                        on_event(StreamEvent::JsonLine(line.to_string()));
                    });
                }
                TurnChunk::Status(status) => {
                    on_event(StreamEvent::Status(status));
                }
            })
            .await?;

        if !buffer.trim().is_empty() {
            let _ = parse_resilient_jsonl(&buffer, |line| {
                on_event(StreamEvent::JsonLine(line.to_string()));
            });
        } else if !received_deltas && let Some(msg) = &last_assistant_message {
            let _ = parse_resilient_jsonl(msg, |line| {
                on_event(StreamEvent::JsonLine(line.to_string()));
            });
        }

        Ok(usage)
    }

    /// Sends a prompt to an active Copilot session and collects the plain-text response
    /// (streaming deltas if enabled, or the final `assistant.message` when `streaming == false`).
    pub async fn send_and_collect_text(
        session: &Session,
        prompt: &str,
        cancel_rx: watch::Receiver<bool>,
    ) -> Result<(String, CopilotUsage), StreamError> {
        Self::send_and_collect_text_with_status(session, prompt, cancel_rx, |_| {}).await
    }

    /// Sends a prompt to an active Copilot session and collects the plain-text response
    /// while forwarding live tool/intent status updates.
    pub async fn send_and_collect_text_with_status<F>(
        session: &Session,
        prompt: &str,
        cancel_rx: watch::Receiver<bool>,
        mut on_status: F,
    ) -> Result<(String, CopilotUsage), StreamError>
    where
        F: FnMut(String) + Send,
    {
        let mut accumulated = String::new();

        let (last_assistant_message, usage) =
            collect_session_turn(session, prompt, cancel_rx, |chunk| match chunk {
                TurnChunk::Delta(delta) => accumulated.push_str(&delta),
                TurnChunk::Status(status) => on_status(status),
            })
            .await?;

        let text = if !accumulated.is_empty() {
            accumulated
        } else {
            last_assistant_message.unwrap_or_default()
        };

        Ok((text, usage))
    }

    /// Clears cached model listings and stops any active client so future calls reload fresh state.
    pub async fn invalidate_cache(&self) {
        {
            let mut active = self.active_auth.lock().await;
            *active = None;
        }
        {
            let mut cache = self.cached_models.lock().await;
            *cache = None;
        }
        self.reset_client().await;
    }

    /// Gracefully stops the underlying Copilot SDK client if running.
    pub async fn shutdown(&self) {
        self.invalidate_cache().await;
    }
}

enum TurnChunk {
    Delta(String),
    Status(String),
}

async fn resolve_auth_chain<P, PFut, R, RFut, S, SFut>(
    stored_oauth: Option<GitHubOAuthToken>,
    now: chrono::DateTime<Utc>,
    mut probe: P,
    mut refresh: R,
    mut reset: S,
) -> (Option<ActiveAuth>, anyhow::Result<CopilotAuthInfo>)
where
    P: FnMut(Option<String>) -> PFut,
    PFut: std::future::Future<Output = anyhow::Result<CopilotAuthInfo>>,
    R: FnMut(String) -> RFut,
    RFut: std::future::Future<Output = Result<GitHubOAuthToken, RefreshError>>,
    S: FnMut() -> SFut,
    SFut: std::future::Future<Output = ()>,
{
    let mut oauth_failure_note: Option<String> = None;

    if let Some(mut oauth_token) = stored_oauth {
        let mut refreshed = false;
        let mut skip_probe = false;

        if oauth_token.needs_refresh(now) && oauth_token.can_refresh(now) {
            match refresh(oauth_token.access_token.clone()).await {
                Ok(new_tok) => {
                    oauth_token = new_tok;
                    refreshed = true;
                }
                Err(RefreshError::InvalidGrant(msg)) => {
                    oauth_failure_note = Some(msg);
                    skip_probe = true;
                }
                Err(RefreshError::Transient(msg)) => {
                    eprintln!(
                        "Warning: GitHub OAuth token refresh failed transiently ({msg}); probing existing token."
                    );
                }
            }
        }

        if !skip_probe {
            let mut probe_res = probe(Some(oauth_token.access_token.clone())).await;
            let probe_failed = match &probe_res {
                Ok(info) => !info.is_authenticated,
                Err(_) => true,
            };

            if probe_failed && !refreshed && oauth_token.can_refresh(now) {
                match refresh(oauth_token.access_token.clone()).await {
                    Ok(new_tok) => {
                        oauth_token = new_tok;
                        probe_res = probe(Some(oauth_token.access_token.clone())).await;
                    }
                    Err(RefreshError::InvalidGrant(msg)) => {
                        oauth_failure_note = Some(msg);
                    }
                    Err(RefreshError::Transient(msg)) => {
                        eprintln!(
                            "Warning: GitHub OAuth retry refresh failed transiently ({msg})."
                        );
                    }
                }
            }

            match probe_res {
                Ok(mut info) if info.is_authenticated => {
                    info.auth_source = Some(CopilotAuthSource::GitHubOAuth);
                    return (Some(ActiveAuth::GitHubOAuth(oauth_token)), Ok(info));
                }
                Ok(info) => {
                    oauth_failure_note = info.status_message.or(oauth_failure_note);
                    reset().await;
                }
                Err(err) => {
                    oauth_failure_note = Some(err.to_string());
                    reset().await;
                }
            }
        }
    }

    match probe(None).await {
        Ok(mut info) if info.is_authenticated => {
            info.auth_source = Some(CopilotAuthSource::ImplicitCli);
            (Some(ActiveAuth::ImplicitCli), Ok(info))
        }
        Ok(mut info) => {
            reset().await;
            if info.status_message.is_none() {
                info.status_message = oauth_failure_note;
            }
            (None, Ok(info))
        }
        Err(err) => {
            reset().await;
            (None, Err(err))
        }
    }
}

async fn collect_session_turn<F>(
    session: &Session,
    prompt: &str,
    mut cancel_rx: watch::Receiver<bool>,
    mut on_chunk: F,
) -> Result<(Option<String>, CopilotUsage), StreamError>
where
    F: FnMut(TurnChunk) + Send,
{
    if *cancel_rx.borrow() {
        return Err(StreamError::Cancelled);
    }

    log_prompt_if_configured(prompt);
    let timeout_dur = resolve_timeout_duration();

    // Subscribe before sending so no early deltas or tool events are lost.
    let mut sub = session.subscribe();

    if let Err(err) = session.send(prompt).await {
        return Err(StreamError::Other(anyhow::anyhow!(
            "Failed to send prompt to Copilot: {err}"
        )));
    }

    if *cancel_rx.borrow() {
        let _ = session.abort().await;
        return Err(StreamError::Cancelled);
    }

    let mut last_assistant_message: Option<String> = None;
    let mut active_tool_calls: HashMap<String, String> = HashMap::new();
    let mut usage = CopilotUsage::default();

    let watchdog = tokio::time::sleep(timeout_dur);
    tokio::pin!(watchdog);

    loop {
        tokio::select! {
            biased;
            res = cancel_rx.changed() => {
                if res.is_err() || *cancel_rx.borrow() {
                    let _ = session.abort().await;
                    return Err(StreamError::Cancelled);
                }
            }
            () = &mut watchdog, if active_tool_calls.is_empty() => {
                let _ = session.abort().await;
                return Err(StreamError::Timeout(timeout_dur));
            }
            ev_res = sub.recv() => {
                match ev_res {
                    Ok(event) => {
                        match event.event_type.as_str() {
                            "assistant.message_delta" => {
                                if let Ok(data) = serde_json::from_value::<AssistantMessageDeltaData>(event.data)
                                    && !data.delta_content.is_empty() {
                                        on_chunk(TurnChunk::Delta(data.delta_content));
                                    }
                                watchdog.as_mut().reset(tokio::time::Instant::now() + timeout_dur);
                            }
                            "assistant.message" => {
                                if let Ok(data) = serde_json::from_value::<AssistantMessageData>(event.data) {
                                    last_assistant_message = Some(data.content);
                                }
                            }
                            "assistant.usage" => {
                                if let Ok(data) = serde_json::from_value::<AssistantUsageData>(event.data) {
                                    accumulate_usage(&mut usage, data);
                                }
                            }
                            "tool.execution_start" => {
                                if let Ok(data) = serde_json::from_value::<ToolExecutionStartData>(event.data) {
                                    let status = format_tool_start(&data.tool_name, data.arguments.as_ref());
                                    active_tool_calls.insert(data.tool_call_id, data.tool_name);
                                    on_chunk(TurnChunk::Status(status));
                                }
                            }
                            "tool.execution_complete" => {
                                if let Ok(data) = serde_json::from_value::<ToolExecutionCompleteData>(event.data) {
                                    let tool_name = active_tool_calls
                                        .remove(&data.tool_call_id)
                                        .unwrap_or_else(|| "tool".to_string());
                                    if let Some(err_status) = format_tool_complete(
                                        &tool_name,
                                        data.success,
                                        data.error.as_ref().map(|e| e.message.as_str()),
                                    ) {
                                        on_chunk(TurnChunk::Status(err_status));
                                    }
                                    if active_tool_calls.is_empty() {
                                        watchdog.as_mut().reset(tokio::time::Instant::now() + timeout_dur);
                                    }
                                }
                            }
                            "session.idle" => {
                                return Ok((last_assistant_message, usage));
                            }
                            "session.error" => {
                                if let Ok(data) = serde_json::from_value::<SessionErrorData>(event.data) {
                                    return Err(StreamError::Other(anyhow::anyhow!(
                                        "Copilot session error ({}): {}",
                                        data.error_type,
                                        data.message
                                    )));
                                }
                                return Err(StreamError::Other(anyhow::anyhow!(
                                    "Copilot session error"
                                )));
                            }
                            _ => {}
                        }
                    }
                    Err(err) => match err.kind() {
                        RecvErrorKind::Lagged(_) => continue,
                        RecvErrorKind::Closed => {
                            return Err(StreamError::Other(anyhow::anyhow!(
                                "Copilot session event stream closed unexpectedly"
                            )));
                        }
                        _ => {
                            return Err(StreamError::Other(anyhow::anyhow!(
                                "Copilot session stream error: {err}"
                            )));
                        }
                    },
                }
            }
        }
    }
}

fn accumulate_usage(usage: &mut CopilotUsage, data: AssistantUsageData) {
    usage.input_tokens = usage.input_tokens.saturating_add(
        data.input_tokens
            .and_then(|v| u64::try_from(v).ok())
            .unwrap_or(0),
    );
    usage.output_tokens = usage.output_tokens.saturating_add(
        data.output_tokens
            .and_then(|v| u64::try_from(v).ok())
            .unwrap_or(0),
    );
    usage.cache_read_tokens = usage.cache_read_tokens.saturating_add(
        data.cache_read_tokens
            .and_then(|v| u64::try_from(v).ok())
            .unwrap_or(0),
    );
    if let Some(cost) = data.cost.filter(|c| c.is_finite() && *c >= 0.0)
        && (cost > 0.0 || usage.multiplier.is_none())
    {
        usage.cost = cost;
        usage.multiplier = Some(cost);
    }
    if !data.model.is_empty() {
        usage.model = Some(data.model);
    }
}

/// Resolves the effective Copilot model ID, preserving an explicit `"auto"` override
/// before falling back to `default_model` and finally `"auto"`.
pub fn resolve_model_override(override_model: &str, default_model: &str) -> String {
    let over = override_model.trim();
    if !over.is_empty() {
        return over.to_string();
    }
    let def = default_model.trim();
    if !def.is_empty() {
        return def.to_string();
    }
    "auto".to_string()
}

fn resolve_session_model(model: Option<&str>) -> &str {
    model
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .unwrap_or("auto")
}

fn resolve_timeout_duration() -> Duration {
    let ms = std::env::var("STITCH_COPILOT_TIMEOUT")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|&v| v > 0)
        .unwrap_or(DEFAULT_TIMEOUT_MS);
    Duration::from_millis(ms)
}

fn log_prompt_if_configured(prompt: &str) {
    let Ok(log_path) = std::env::var("STITCH_PROMPT_LOG") else {
        return;
    };
    let trimmed = log_path.trim();
    if trimmed.is_empty() {
        return;
    }

    let timestamp = chrono::Utc::now().to_rfc3339();
    match std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(trimmed)
    {
        Ok(mut file) => {
            if let Err(err) = writeln!(file, "\n=== [{timestamp}] ===\n{prompt}") {
                eprintln!("Warning: failed to write STITCH_PROMPT_LOG to {trimmed}: {err}");
            }
        }
        Err(err) => {
            eprintln!("Warning: failed to open STITCH_PROMPT_LOG at {trimmed}: {err}");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{
        BUNDLED_RUNTIME_DIR_NAME, RUNTIME_NODE_NAME, RUNTIME_WRAPPER_NAME, TurnCancelSlot,
        accumulate_usage, resolve_packaged_runtime_near_exe, resolve_session_model,
    };
    use crate::infrastructure::github_oauth::GitHubAuthService;
    use crate::types::CopilotUsage;
    use github_copilot_sdk::session_events::AssistantUsageData;

    fn make_assistant_usage(
        input_tokens: i64,
        output_tokens: i64,
        cache_read_tokens: i64,
        cost: Option<f64>,
        model: &str,
    ) -> AssistantUsageData {
        serde_json::from_value(serde_json::json!({
            "inputTokens": input_tokens,
            "outputTokens": output_tokens,
            "cacheReadTokens": cache_read_tokens,
            "cost": cost,
            "model": model,
        }))
        .expect("valid AssistantUsageData json")
    }

    #[test]
    fn accumulate_usage_sums_tokens_but_does_not_sum_billing_multiplier_across_calls() {
        let mut usage = CopilotUsage::default();
        for _ in 0..6 {
            accumulate_usage(
                &mut usage,
                make_assistant_usage(100, 25, 40, Some(0.25), "mai-code-flash"),
            );
        }

        assert_eq!(usage.input_tokens, 600);
        assert_eq!(usage.output_tokens, 150);
        assert_eq!(usage.cache_read_tokens, 240);
        assert!((usage.cost - 0.25).abs() < 1e-9);
        assert_eq!(usage.multiplier, Some(0.25));
        assert_eq!(usage.model.as_deref(), Some("mai-code-flash"));
    }

    #[test]
    fn accumulate_usage_preserves_nonzero_multiplier_and_supports_free_0x_and_omitted_cost() {
        let mut usage = CopilotUsage::default();
        accumulate_usage(
            &mut usage,
            make_assistant_usage(100, 20, 0, Some(0.25), "mai-code-flash"),
        );
        accumulate_usage(
            &mut usage,
            make_assistant_usage(50, 10, 0, None, "mai-code-flash"),
        );
        accumulate_usage(
            &mut usage,
            make_assistant_usage(25, 5, 0, Some(0.0), "mai-code-flash"),
        );
        assert_eq!(usage.multiplier, Some(0.25));
        assert!((usage.cost - 0.25).abs() < 1e-9);

        let mut free_usage = CopilotUsage::default();
        accumulate_usage(
            &mut free_usage,
            make_assistant_usage(100, 20, 0, Some(0.0), "gpt-4.1"),
        );
        assert_eq!(free_usage.multiplier, Some(0.0));
        assert!((free_usage.cost - 0.0).abs() < 1e-9);

        let mut omitted_usage = CopilotUsage::default();
        accumulate_usage(
            &mut omitted_usage,
            make_assistant_usage(100, 20, 0, None, "mai-code-flash"),
        );
        assert_eq!(omitted_usage.multiplier, None);
    }

    #[test]
    fn resolve_session_model_passes_auto_and_trims_custom_models() {
        assert_eq!(resolve_session_model(Some("auto")), "auto");
        assert_eq!(resolve_session_model(None), "auto");
        assert_eq!(resolve_session_model(Some("  ")), "auto");
        assert_eq!(
            resolve_session_model(Some(" claude-sonnet-4.5 ")),
            "claude-sonnet-4.5"
        );
    }

    #[test]
    fn resolve_packaged_runtime_near_exe_finds_valid_bundle_and_ignores_incomplete_dirs() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "stitch-rs-copilot-runtime-test-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("create temp root");

        let fake_exe = root.join("stitch-rs");
        assert_eq!(resolve_packaged_runtime_near_exe(&fake_exe), None);

        let runtime_dir = root.join(BUNDLED_RUNTIME_DIR_NAME);
        std::fs::create_dir_all(&runtime_dir).expect("create runtime dir");
        let wrapper = runtime_dir.join(RUNTIME_WRAPPER_NAME);
        std::fs::write(&wrapper, b"wrapper").expect("write wrapper");
        assert_eq!(resolve_packaged_runtime_near_exe(&fake_exe), None);

        let runtime_node = runtime_dir.join(RUNTIME_NODE_NAME);
        std::fs::write(&runtime_node, b"runtime").expect("write runtime.node");
        assert_eq!(resolve_packaged_runtime_near_exe(&fake_exe), Some(wrapper));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn turn_cancel_slot_cancels_active_turn_and_clears_on_drop() {
        let slot = TurnCancelSlot::default();
        assert!(!slot.cancel_current());

        let (rx, guard) = slot.begin_turn();
        assert!(!*rx.borrow());
        assert!(slot.cancel_current());
        assert!(*rx.borrow());

        drop(guard);
        assert!(!slot.cancel_current());
    }

    #[test]
    fn turn_cancel_slot_stale_guard_drop_does_not_clear_newer_turn() {
        let slot = TurnCancelSlot::default();
        let (rx1, guard1) = slot.begin_turn();
        assert!(slot.cancel_current());
        assert!(*rx1.borrow());

        let (rx2, guard2) = slot.begin_turn();
        assert!(!*rx2.borrow());

        // Dropping the older turn's guard must not clobber turn 2's cancel handle.
        drop(guard1);
        assert!(slot.cancel_current());
        assert!(*rx2.borrow());

        drop(guard2);
        assert!(!slot.cancel_current());
    }

    #[tokio::test]
    async fn resolve_and_check_auth_falls_back_to_implicit_when_no_oauth_token() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        let path = std::env::temp_dir()
            .join(format!("stitch-rs-copilot-auth-test-{nanos}"))
            .join("settings.json");
        let store = Arc::new(
            crate::infrastructure::settings::SettingsStore::with_path_no_keychain(path.clone()),
        );
        let auth = Arc::new(GitHubAuthService::new(store.clone()));
        let service = super::CopilotService::new(auth);

        assert_eq!(service.resolve_active_token().await, None);

        let token = crate::types::GitHubOAuthToken {
            access_token: "gho_stored_123".to_string(),
            token_type: Some("bearer".to_string()),
            scope: None,
            expires_at: None,
            refresh_token: None,
            refresh_token_expires_at: None,
        };
        store.save_github_oauth_token(&token).expect("save token");
        assert_eq!(
            service.resolve_active_token().await.as_deref(),
            Some("gho_stored_123")
        );

        service.sign_out_github().await.expect("sign out");
        assert_eq!(service.resolve_active_token().await, None);
        assert_eq!(store.load_github_oauth_token().expect("load"), None);
    }

    fn make_oauth_token(
        access_token: &str,
        expires_at: Option<chrono::DateTime<chrono::Utc>>,
        refresh_token: Option<&str>,
    ) -> crate::types::GitHubOAuthToken {
        crate::types::GitHubOAuthToken {
            access_token: access_token.to_string(),
            token_type: Some("bearer".to_string()),
            scope: None,
            expires_at,
            refresh_token: refresh_token.map(str::to_string),
            refresh_token_expires_at: None,
        }
    }

    #[tokio::test]
    async fn resolve_auth_chain_stops_on_valid_oauth_without_implicit_probe() {
        let now = chrono::Utc::now();
        let stored = make_oauth_token("gho_valid", None, None);
        let probed = std::sync::Mutex::new(Vec::<Option<String>>::new());

        let (active, res) = super::resolve_auth_chain(
            Some(stored.clone()),
            now,
            |tok| {
                probed.lock().expect("lock").push(tok);
                async {
                    Ok(crate::types::CopilotAuthInfo {
                        is_authenticated: true,
                        login: Some("octocat".to_string()),
                        ..Default::default()
                    })
                }
            },
            |_| async { panic!("refresh should not be called") },
            || async {},
        )
        .await;

        assert_eq!(
            *probed.lock().expect("lock"),
            vec![Some("gho_valid".to_string())]
        );
        assert!(matches!(active, Some(super::ActiveAuth::GitHubOAuth(t)) if t == stored));
        let info = res.expect("auth ok");
        assert!(info.is_authenticated);
        assert_eq!(
            info.auth_source,
            Some(crate::types::CopilotAuthSource::GitHubOAuth)
        );
    }

    #[tokio::test]
    async fn resolve_auth_chain_falls_back_to_implicit_when_oauth_probe_fails() {
        let now = chrono::Utc::now();
        let stored = make_oauth_token("gho_bad", None, None);
        let probed = std::sync::Mutex::new(Vec::<Option<String>>::new());
        let reset_count = std::sync::atomic::AtomicUsize::new(0);

        let (active, res) = super::resolve_auth_chain(
            Some(stored),
            now,
            |tok| {
                let is_implicit = tok.is_none();
                probed.lock().expect("lock").push(tok);
                async move {
                    Ok(crate::types::CopilotAuthInfo {
                        is_authenticated: is_implicit,
                        login: is_implicit.then(|| "cli-user".to_string()),
                        ..Default::default()
                    })
                }
            },
            |_| async { panic!("refresh should not be called without refresh_token") },
            || {
                reset_count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                async {}
            },
        )
        .await;

        assert_eq!(
            *probed.lock().expect("lock"),
            vec![Some("gho_bad".to_string()), None]
        );
        assert_eq!(reset_count.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert!(matches!(active, Some(super::ActiveAuth::ImplicitCli)));
        let info = res.expect("implicit ok");
        assert_eq!(
            info.auth_source,
            Some(crate::types::CopilotAuthSource::ImplicitCli)
        );
        assert_eq!(info.login.as_deref(), Some("cli-user"));
    }

    #[tokio::test]
    async fn resolve_auth_chain_refreshes_expired_token_before_probing() {
        let now = chrono::Utc::now();
        let expired = make_oauth_token(
            "ghu_old",
            Some(now - chrono::Duration::minutes(1)),
            Some("ghr_1"),
        );
        let rotated = make_oauth_token(
            "ghu_new",
            Some(now + chrono::Duration::hours(8)),
            Some("ghr_2"),
        );
        let probed = std::sync::Mutex::new(Vec::<Option<String>>::new());

        let rotated_clone = rotated.clone();
        let (active, res) = super::resolve_auth_chain(
            Some(expired),
            now,
            |tok| {
                probed.lock().expect("lock").push(tok);
                async {
                    Ok(crate::types::CopilotAuthInfo {
                        is_authenticated: true,
                        ..Default::default()
                    })
                }
            },
            move |expected| {
                assert_eq!(expected, "ghu_old");
                let r = rotated_clone.clone();
                async move { Ok(r) }
            },
            || async {},
        )
        .await;

        assert_eq!(
            *probed.lock().expect("lock"),
            vec![Some("ghu_new".to_string())]
        );
        assert!(matches!(active, Some(super::ActiveAuth::GitHubOAuth(t)) if t == rotated));
        assert_eq!(
            res.expect("ok").auth_source,
            Some(crate::types::CopilotAuthSource::GitHubOAuth)
        );
    }

    #[tokio::test]
    async fn resolve_auth_chain_retries_refresh_when_unexpired_probe_fails() {
        let now = chrono::Utc::now();
        let stored = make_oauth_token(
            "ghu_revoked",
            Some(now + chrono::Duration::hours(4)),
            Some("ghr_1"),
        );
        let rotated = make_oauth_token(
            "ghu_refreshed",
            Some(now + chrono::Duration::hours(8)),
            Some("ghr_2"),
        );
        let probed = std::sync::Mutex::new(Vec::<Option<String>>::new());

        let rotated_clone = rotated.clone();
        let (active, res) = super::resolve_auth_chain(
            Some(stored),
            now,
            |tok| {
                let ok = tok.as_deref() == Some("ghu_refreshed");
                probed.lock().expect("lock").push(tok);
                async move {
                    Ok(crate::types::CopilotAuthInfo {
                        is_authenticated: ok,
                        ..Default::default()
                    })
                }
            },
            move |_| {
                let r = rotated_clone.clone();
                async move { Ok(r) }
            },
            || async {},
        )
        .await;

        assert_eq!(
            *probed.lock().expect("lock"),
            vec![
                Some("ghu_revoked".to_string()),
                Some("ghu_refreshed".to_string())
            ]
        );
        assert!(matches!(active, Some(super::ActiveAuth::GitHubOAuth(t)) if t == rotated));
        assert_eq!(
            res.expect("ok").auth_source,
            Some(crate::types::CopilotAuthSource::GitHubOAuth)
        );
    }

    #[tokio::test]
    async fn resolve_auth_chain_returns_unauthenticated_when_both_fail() {
        let now = chrono::Utc::now();
        let stored = make_oauth_token("gho_bad", None, None);

        let (active, res) = super::resolve_auth_chain(
            Some(stored),
            now,
            |tok| async move {
                Ok(crate::types::CopilotAuthInfo {
                    is_authenticated: false,
                    status_message: tok.map(|_| "OAuth token rejected".to_string()),
                    ..Default::default()
                })
            },
            |_| async {
                Err(
                    crate::infrastructure::github_oauth::RefreshError::InvalidGrant(
                        "revoked".into(),
                    ),
                )
            },
            || async {},
        )
        .await;

        assert!(active.is_none());
        let info = res.expect("unauth info");
        assert!(!info.is_authenticated);
        assert_eq!(info.auth_source, None);
        assert_eq!(info.status_message.as_deref(), Some("OAuth token rejected"));
    }

    #[test]
    fn build_client_options_isolates_home_only_with_explicit_token() {
        let home = std::env::temp_dir().join(format!(
            "stitch_isolated_home_{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));

        let with_tok = super::CopilotService::build_client_options(Some("gho_test_token"), Some(&home));
        assert_eq!(with_tok.base_directory.as_deref(), Some(home.as_path()));
        assert!(home.is_dir());

        let without_tok = super::CopilotService::build_client_options(None, Some(&home));
        assert_eq!(without_tok.base_directory, None);

        let blank_tok = super::CopilotService::build_client_options(Some("   "), Some(&home));
        assert_eq!(blank_tok.base_directory, None);

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn build_session_config_isolates_config_dir_and_disables_session_store() {
        let config_dir = std::path::PathBuf::from("/tmp/stitch-session-config-test");
        let work_dir = std::path::PathBuf::from("/tmp/stitch-worktree-test");

        let cfg = super::build_session_config(
            super::SessionOptions {
                model: Some("   ".to_string()),
                streaming: true,
                working_directory: Some(work_dir.clone()),
                tools: Vec::new(),
                available_tools: None,
                label: "Test".to_string(),
            },
            config_dir.clone(),
        );

        assert_eq!(cfg.config_directory, Some(config_dir));
        assert_eq!(cfg.enable_session_store, Some(false));
        assert_eq!(cfg.model.as_deref(), Some("auto"));
        assert_eq!(cfg.working_directory, Some(work_dir));
        assert_eq!(
            cfg.trust_working_directory,
            Some(github_copilot_sdk::types::WorkingDirectoryTrust::Session)
        );
    }

    #[test]
    fn cleanup_stale_session_dirs_removes_only_other_pid_sessions() {
        let root = std::env::temp_dir().join(format!(
            "stitch_stale_sessions_{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let other_pid = root.join("session-100-1");
        let current_pid = root.join("session-200-1");
        let malformed = root.join("session-bad");
        let unrelated = root.join("keep-me");

        std::fs::create_dir_all(&other_pid).unwrap();
        std::fs::create_dir_all(&current_pid).unwrap();
        std::fs::create_dir_all(&malformed).unwrap();
        std::fs::create_dir_all(&unrelated).unwrap();

        super::cleanup_stale_session_dirs(&root, 200);

        assert!(!other_pid.exists());
        assert!(!malformed.exists());
        assert!(current_pid.is_dir());
        assert!(unrelated.is_dir());

        let _ = std::fs::remove_dir_all(&root);
    }
}
