//! Runtime glue for cloud sync: owns the session, runs a background loop (on start, after local
//! changes, every few minutes, with exponential backoff while offline) and reports status.
//! Sync is optional: with no project configured or no account, it stays idle and the app is
//! fully functional.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex as AsyncMutex, Notify};

use crate::db::{kv_get, Db, KvTable};
use crate::error::{AppError, AppResult};
use crate::models::{SyncConfig, SyncStatus};
use crate::services::prefs;
use crate::sync::auth::{validate_credentials, AuthClient, Session};
use crate::sync::engine::{self, SyncReport};
use crate::sync::remote::{http_client, Remote, SupabaseRemote};
use crate::sync::secrets::SecretStore;

const INTERVAL: Duration = Duration::from_secs(180);
const DEBOUNCE: Duration = Duration::from_secs(3);

#[derive(Serialize, Deserialize)]
struct StoredSession {
    url: String,
    refresh_token: String,
    user_id: String,
    email: String,
}

#[derive(Default)]
struct Runtime {
    state: Option<String>,
    last_error: Option<String>,
    failures: u32,
    backoff_until: Option<Instant>,
}

pub type StatusListener = Box<dyn Fn(SyncStatus, bool) + Send + Sync>;

pub struct SyncService {
    db: Arc<Db>,
    http: reqwest::Client,
    secrets: Box<dyn SecretStore>,
    session: AsyncMutex<Option<Session>>,
    running: AsyncMutex<()>,
    runtime: Mutex<Runtime>,
    kick: Notify,
    device_id: String,
    listener: StatusListener,
}

impl SyncService {
    pub fn new(db: Arc<Db>, secrets: Box<dyn SecretStore>, device_id: String, listener: StatusListener) -> Self {
        SyncService {
            db,
            http: http_client(),
            secrets,
            session: AsyncMutex::new(None),
            running: AsyncMutex::new(()),
            runtime: Mutex::new(Runtime::default()),
            kick: Notify::new(),
            device_id,
            listener,
        }
    }

    fn config(&self) -> AppResult<Option<SyncConfig>> {
        let c = self.db.read(prefs::sync_config)?;
        Ok((!c.url.is_empty() && !c.publishable_key.is_empty()).then_some(c))
    }

    fn stored(&self) -> Option<StoredSession> {
        self.secrets.get().ok().flatten().and_then(|s| serde_json::from_str(&s).ok())
    }

    pub fn status(&self) -> SyncStatus {
        let rt = self.runtime.lock().unwrap_or_else(|p| p.into_inner());
        let configured = self.config().ok().flatten().is_some();
        // No keychain access until sync is configured.
        let stored = if configured { self.stored() } else { None };
        let (pending, failed, conflicts) = self.db.read(engine::counts).unwrap_or((0, 0, 0));
        let last_sync_at = self.db.read(|c| kv_get(c, KvTable::Meta, "last_sync_at")).ok().flatten();
        let state = if !configured {
            "disabled".to_string()
        } else if stored.is_none() {
            "signed_out".to_string()
        } else {
            rt.state.clone().unwrap_or_else(|| "idle".into())
        };
        SyncStatus {
            configured,
            signed_in: stored.is_some(),
            email: stored.map(|s| s.email),
            state,
            last_sync_at,
            pending_ops: pending,
            failed_ops: failed,
            open_conflicts: conflicts,
            last_error: rt.last_error.clone(),
            device_id: self.device_id.clone(),
        }
    }

    fn set_state(&self, state: &str, error: Option<String>, data_changed: bool) {
        {
            let mut rt = self.runtime.lock().unwrap_or_else(|p| p.into_inner());
            rt.state = Some(state.into());
            rt.last_error = error;
        }
        (self.listener)(self.status(), data_changed);
    }

    /// Ask for a sync soon (debounced). Cheap; call after local writes.
    pub fn kick(&self) {
        self.kick.notify_one();
    }

    fn auth<'a>(&'a self, cfg: &'a SyncConfig) -> AuthClient<'a> {
        AuthClient { http: &self.http, url: &cfg.url, publishable_key: &cfg.publishable_key }
    }

    pub async fn sign_in(&self, email: &str, password: &str, create_account: bool) -> AppResult<SyncStatus> {
        let email = email.trim();
        validate_credentials(email, password)?;
        let cfg = self.config()?.ok_or_else(|| AppError::Validation("Add your Supabase URL and publishable key first.".into()))?;
        let client = self.auth(&cfg);
        let session = if create_account {
            match client.sign_up(email, password).await? {
                Some(s) => s,
                None => {
                    return Err(AppError::Auth(
                        "Account created. Confirm the email Supabase sent you, then sign in here.".into(),
                    ))
                }
            }
        } else {
            client.sign_in(email, password).await?
        };
        if let Err(e) = self.db.read(|c| engine::link_account(c, &session.user_id, &session.email)) {
            let _ = client.sign_out(&session.access_token).await;
            return Err(e);
        }
        self.store_session(&cfg, &session)?;
        *self.session.lock().await = Some(session);
        self.runtime.lock().unwrap_or_else(|p| p.into_inner()).failures = 0;
        self.set_state("idle", None, false);
        self.kick();
        Ok(self.status())
    }

    fn store_session(&self, cfg: &SyncConfig, s: &Session) -> AppResult<()> {
        let stored = StoredSession {
            url: cfg.url.clone(),
            refresh_token: s.refresh_token.clone(),
            user_id: s.user_id.clone(),
            email: s.email.clone(),
        };
        self.secrets.set(&serde_json::to_string(&stored)?)
    }

    /// Signs out on this device. Local data stays (it belongs to the linked account).
    pub async fn sign_out(&self) -> AppResult<SyncStatus> {
        let session = self.session.lock().await.take();
        if let (Some(s), Some(cfg)) = (session, self.config()?) {
            if let Err(e) = self.auth(&cfg).sign_out(&s.access_token).await {
                tracing::warn!("remote sign-out failed (token will expire): {e}");
            }
        }
        self.secrets.delete()?;
        self.set_state("signed_out", None, false);
        Ok(self.status())
    }

    async fn ensure_session(&self, force_refresh: bool) -> AppResult<Option<(SyncConfig, Session)>> {
        let Some(cfg) = self.config()? else { return Ok(None) };
        let mut guard = self.session.lock().await;
        if let Some(s) = guard.as_ref() {
            if !force_refresh && !s.needs_refresh() {
                return Ok(Some((cfg, s.clone())));
            }
        }
        let refresh_token = match (guard.as_ref(), self.stored()) {
            (Some(s), _) => s.refresh_token.clone(),
            (None, Some(st)) if st.url == cfg.url => st.refresh_token,
            _ => return Ok(None),
        };
        match self.auth(&cfg).refresh(&refresh_token).await {
            Ok(s) => {
                self.store_session(&cfg, &s)?;
                *guard = Some(s.clone());
                Ok(Some((cfg, s)))
            }
            Err(AppError::Auth(msg)) => {
                // Revoked or expired refresh token: the user must sign in again.
                *guard = None;
                self.secrets.delete()?;
                Err(AppError::Auth(format!("Please sign in again ({msg}).")))
            }
            Err(e) => Err(e),
        }
    }

    /// Holds off sync passes while the caller replaces local data (backup import).
    pub async fn exclusive(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.running.lock().await
    }

    pub async fn sync_now(&self) -> AppResult<SyncReport> {
        let _running = self.running.lock().await;
        let Some((cfg, session)) = self.ensure_session(false).await? else {
            return Err(AppError::Validation("Sync is not set up on this device.".into()));
        };
        self.set_state("syncing", None, false);
        let remote = SupabaseRemote { http: self.http.clone(), url: cfg.url.clone(), publishable_key: cfg.publishable_key.clone() };
        let mut result = engine::sync_once(&self.db, &remote, &session.access_token, &session.user_id).await;
        if matches!(result, Err(AppError::Auth(_))) {
            // A failed refresh is recorded like any other failure, not left showing "syncing" (review 2026-12-08).
            match self.ensure_session(true).await {
                Ok(Some((_, s))) => result = engine::sync_once(&self.db, &remote, &s.access_token, &s.user_id).await,
                Ok(None) => {}
                Err(e) => result = Err(e),
            }
        }
        match &result {
            Ok(report) => {
                let _ = remote
                    .touch_device(&session.access_token, &self.device_id, std::env::consts::OS, env!("CARGO_PKG_VERSION"))
                    .await;
                let _ = self.db.read(engine::prune);
                {
                    let mut rt = self.runtime.lock().unwrap_or_else(|p| p.into_inner());
                    rt.failures = 0;
                    rt.backoff_until = None;
                }
                let err = (report.rejected > 0).then(|| format!("{} change(s) were rejected by the server", report.rejected));
                self.set_state("idle", err, report.pulled > 0 || report.conflicts > 0);
            }
            Err(AppError::Offline(m)) => {
                let wait = {
                    let mut rt = self.runtime.lock().unwrap_or_else(|p| p.into_inner());
                    rt.failures = (rt.failures + 1).min(10);
                    let base = 15u64.saturating_mul(1 << rt.failures.min(6));
                    let jitter = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_millis()).unwrap_or(0) % 10) as u64;
                    let wait = Duration::from_secs(base.min(900) + jitter);
                    rt.backoff_until = Some(Instant::now() + wait);
                    wait
                };
                self.set_state("offline", Some(format!("Offline. Retrying in about {} s. ({m})", wait.as_secs())), false);
            }
            Err(e) => self.set_state("error", Some(e.to_string()), false),
        }
        result
    }

    /// Background loop; never returns.
    pub async fn run(self: Arc<Self>) {
        let _ = self.db.read(engine::recover_inflight);
        loop {
            let backoff = self.runtime.lock().unwrap_or_else(|p| p.into_inner()).backoff_until;
            let can_sync = self.config().ok().flatten().is_some() && self.stored().is_some();
            if can_sync && backoff.is_none_or(|t| Instant::now() >= t) {
                if let Err(e) = self.sync_now().await {
                    tracing::debug!("sync pass ended: {e}");
                }
            }
            tokio::select! {
                _ = self.kick.notified() => tokio::time::sleep(DEBOUNCE).await,
                _ = tokio::time::sleep(INTERVAL) => {}
            }
        }
    }
}
