//! Supabase Auth (GoTrue) over HTTPS from Rust. Email + password, publishable key only.
//! Rust owns the session: the refresh token lives in the OS keychain, the short-lived access
//! token only in memory, and neither ever reaches the webview.

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::error::{AppError, AppResult};
use crate::sync::remote::map_reqwest;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub access_token: String,
    pub refresh_token: String,
    /// Unix seconds.
    pub expires_at: i64,
    pub user_id: String,
    pub email: String,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    refresh_token: String,
    expires_in: i64,
    user: User,
}

#[derive(Deserialize)]
struct User {
    id: String,
    email: Option<String>,
}

#[derive(Deserialize)]
struct ErrorBody {
    error_description: Option<String>,
    msg: Option<String>,
    message: Option<String>,
    error: Option<String>,
}

pub struct AuthClient<'a> {
    pub http: &'a reqwest::Client,
    pub url: &'a str,
    pub publishable_key: &'a str,
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

impl AuthClient<'_> {
    async fn post(&self, path: &str, body: serde_json::Value, bearer: Option<&str>) -> AppResult<reqwest::Response> {
        let mut req = self
            .http
            .post(format!("{}/auth/v1{path}", self.url))
            .header("apikey", self.publishable_key)
            .json(&body);
        if let Some(t) = bearer {
            req = req.bearer_auth(t);
        }
        let resp = req.send().await.map_err(|e| match map_reqwest(e) {
            crate::sync::remote::RemoteError::Offline(m) => AppError::Offline(m),
            other => AppError::Auth(format!("{other:?}")),
        })?;
        if resp.status().is_success() {
            return Ok(resp);
        }
        let status = resp.status();
        let body: Option<ErrorBody> = resp.json().await.ok();
        let msg = body
            .and_then(|b| b.error_description.or(b.msg).or(b.message).or(b.error))
            .unwrap_or_else(|| status.to_string());
        if status.is_server_error() {
            return Err(AppError::Offline(msg));
        }
        Err(AppError::Auth(msg))
    }

    async fn token(&self, grant: &str, body: serde_json::Value) -> AppResult<Session> {
        let resp = self.post(&format!("/token?grant_type={grant}"), body, None).await?;
        let t: TokenResponse = resp.json().await.map_err(|e| AppError::Auth(e.to_string()))?;
        Ok(Session {
            access_token: t.access_token,
            refresh_token: t.refresh_token,
            expires_at: now() + t.expires_in,
            user_id: t.user.id,
            email: t.user.email.unwrap_or_default(),
        })
    }

    pub async fn sign_in(&self, email: &str, password: &str) -> AppResult<Session> {
        self.token("password", json!({ "email": email, "password": password })).await
    }

    /// Returns None when the project requires email confirmation before the first sign-in.
    pub async fn sign_up(&self, email: &str, password: &str) -> AppResult<Option<Session>> {
        let resp = self.post("/signup", json!({ "email": email, "password": password }), None).await?;
        let v: serde_json::Value = resp.json().await.map_err(|e| AppError::Auth(e.to_string()))?;
        if v.get("access_token").is_some() {
            let t: TokenResponse = serde_json::from_value(v)?;
            return Ok(Some(Session {
                access_token: t.access_token,
                refresh_token: t.refresh_token,
                expires_at: now() + t.expires_in,
                user_id: t.user.id,
                email: t.user.email.unwrap_or_default(),
            }));
        }
        Ok(None)
    }

    pub async fn refresh(&self, refresh_token: &str) -> AppResult<Session> {
        self.token("refresh_token", json!({ "refresh_token": refresh_token })).await
    }

    pub async fn sign_out(&self, access_token: &str) -> AppResult<()> {
        self.post("/logout", json!({}), Some(access_token)).await.map(|_| ())
    }
}

impl Session {
    pub fn needs_refresh(&self) -> bool {
        self.expires_at - now() < 120
    }
}

pub fn validate_credentials(email: &str, password: &str) -> AppResult<()> {
    if !email.contains('@') || email.len() < 5 {
        return Err(AppError::Validation("Enter a valid email address.".into()));
    }
    if password.len() < 8 {
        return Err(AppError::Validation("Use a password of at least 8 characters.".into()));
    }
    Ok(())
}
