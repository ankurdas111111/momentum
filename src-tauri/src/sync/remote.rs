//! The server side of sync, behind a trait so the engine can be tested against an in-memory
//! implementation with the same semantics as supabase/migrations (apply_ops + RLS).

use std::future::Future;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

#[derive(Debug, Clone, Serialize)]
pub struct OpRequest {
    pub op_id: String,
    pub entity: String,
    pub id: String,
    pub op: String,
    pub patch: Map<String, Value>,
    pub base_version: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct ServerRow {
    pub id: String,
    pub entity: String,
    pub data: Map<String, Value>,
    pub version: i64,
    pub server_seq: i64,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct OpResult {
    pub op_id: String,
    /// applied | duplicate | conflict | rejected
    pub status: String,
    pub version: Option<i64>,
    pub row: Option<ServerRow>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RemoteError {
    /// Network unreachable / timeout: retry later.
    Offline(String),
    /// Token rejected: refresh and retry once.
    Unauthorized,
    Server(String),
}

pub trait Remote: Send + Sync {
    fn apply_ops(&self, token: &str, ops: Vec<OpRequest>) -> impl Future<Output = Result<Vec<OpResult>, RemoteError>> + Send;
    fn pull(&self, token: &str, after_seq: i64, limit: i64) -> impl Future<Output = Result<Vec<ServerRow>, RemoteError>> + Send;
    fn touch_device(&self, token: &str, device_id: &str, platform: &str, app_version: &str) -> impl Future<Output = Result<(), RemoteError>> + Send;
}

/// PostgREST client for the Supabase project. Uses only the publishable key + the user's JWT;
/// row access is decided by RLS on the server.
pub struct SupabaseRemote {
    pub http: reqwest::Client,
    pub url: String,
    pub publishable_key: String,
}

pub fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .connect_timeout(Duration::from_secs(10))
        .user_agent(concat!("Momentum/", env!("CARGO_PKG_VERSION")))
        .build()
        .expect("http client")
}

pub fn map_reqwest(e: reqwest::Error) -> RemoteError {
    if e.is_connect() || e.is_timeout() || e.is_request() {
        RemoteError::Offline(e.to_string())
    } else {
        RemoteError::Server(e.to_string())
    }
}

async fn check(resp: reqwest::Response) -> Result<reqwest::Response, RemoteError> {
    let status = resp.status();
    if status.is_success() {
        return Ok(resp);
    }
    if status.as_u16() == 401 {
        return Err(RemoteError::Unauthorized);
    }
    let body = resp.text().await.unwrap_or_default();
    let detail: String = body.chars().take(300).collect();
    if status.is_server_error() {
        Err(RemoteError::Offline(format!("server {status}: {detail}")))
    } else {
        Err(RemoteError::Server(format!("{status}: {detail}")))
    }
}

impl SupabaseRemote {
    fn req(&self, method: reqwest::Method, path: &str, token: &str) -> reqwest::RequestBuilder {
        self.http
            .request(method, format!("{}{path}", self.url))
            .header("apikey", &self.publishable_key)
            .bearer_auth(token)
    }
}

impl Remote for SupabaseRemote {
    async fn apply_ops(&self, token: &str, ops: Vec<OpRequest>) -> Result<Vec<OpResult>, RemoteError> {
        let resp = self
            .req(reqwest::Method::POST, "/rest/v1/rpc/apply_ops", token)
            .json(&json!({ "ops": ops }))
            .send()
            .await
            .map_err(map_reqwest)?;
        check(resp).await?.json().await.map_err(|e| RemoteError::Server(e.to_string()))
    }

    async fn pull(&self, token: &str, after_seq: i64, limit: i64) -> Result<Vec<ServerRow>, RemoteError> {
        let path = format!(
            "/rest/v1/sync_records?select=id,entity,data,version,server_seq,deleted_at&server_seq=gt.{after_seq}&order=server_seq.asc&limit={limit}"
        );
        let resp = self.req(reqwest::Method::GET, &path, token).send().await.map_err(map_reqwest)?;
        check(resp).await?.json().await.map_err(|e| RemoteError::Server(e.to_string()))
    }

    async fn touch_device(&self, token: &str, device_id: &str, platform: &str, app_version: &str) -> Result<(), RemoteError> {
        let resp = self
            .req(reqwest::Method::POST, "/rest/v1/rpc/touch_device", token)
            .json(&json!({ "p_device_id": device_id, "p_platform": platform, "p_app_version": app_version }))
            .send()
            .await
            .map_err(map_reqwest)?;
        check(resp).await.map(|_| ())
    }
}

#[cfg(test)]
pub mod fake {
    //! In-memory server with the same per-op semantics as apply_ops in
    //! supabase/migrations/*_momentum_sync.sql. Tokens are user ids.
    use super::*;
    use std::collections::{HashMap, HashSet};
    use std::sync::Mutex;

    #[derive(Default)]
    pub struct FakeRemote {
        state: Mutex<State>,
        pub offline: Mutex<bool>,
    }

    #[derive(Default)]
    struct State {
        rows: HashMap<(String, String), ServerRow>,
        applied: HashSet<(String, String)>,
        seq: i64,
    }

    impl FakeRemote {
        pub fn row(&self, user: &str, id: &str) -> Option<ServerRow> {
            self.state.lock().unwrap().rows.get(&(user.to_string(), id.to_string())).cloned()
        }
        fn guard(&self) -> Result<(), RemoteError> {
            if *self.offline.lock().unwrap() {
                Err(RemoteError::Offline("unreachable".into()))
            } else {
                Ok(())
            }
        }
    }

    impl Remote for FakeRemote {
        async fn apply_ops(&self, user: &str, ops: Vec<OpRequest>) -> Result<Vec<OpResult>, RemoteError> {
            self.guard()?;
            let mut s = self.state.lock().unwrap();
            let mut out = Vec::new();
            for op in ops {
                let key = (user.to_string(), op.id.clone());
                if s.applied.contains(&(user.to_string(), op.op_id.clone())) {
                    let row = s.rows.get(&key).cloned();
                    out.push(OpResult { op_id: op.op_id, status: "duplicate".into(), version: row.as_ref().map(|r| r.version), row, reason: None });
                    continue;
                }
                let current = s.rows.get(&key).cloned();
                if let Some(cur) = &current {
                    if cur.entity != op.entity {
                        out.push(OpResult { op_id: op.op_id, status: "rejected".into(), version: None, row: None, reason: Some("entity mismatch".into()) });
                        continue;
                    }
                    if op.base_version != Some(cur.version) {
                        out.push(OpResult { op_id: op.op_id, status: "conflict".into(), version: Some(cur.version), row: current.clone(), reason: None });
                        continue;
                    }
                }
                s.seq += 1;
                let seq = s.seq;
                let mut data = current.as_ref().map(|c| c.data.clone()).unwrap_or_default();
                for (k, v) in op.patch {
                    data.insert(k, v);
                }
                let row = ServerRow {
                    id: op.id.clone(),
                    entity: op.entity.clone(),
                    data,
                    version: current.as_ref().map(|c| c.version + 1).unwrap_or(1),
                    server_seq: seq,
                    deleted_at: if op.op == "delete" { Some("2026-12-05T00:00:00Z".into()) } else { None },
                };
                s.rows.insert(key, row.clone());
                s.applied.insert((user.to_string(), op.op_id.clone()));
                out.push(OpResult { op_id: op.op_id, status: "applied".into(), version: Some(row.version), row: Some(row), reason: None });
            }
            Ok(out)
        }

        async fn pull(&self, user: &str, after_seq: i64, limit: i64) -> Result<Vec<ServerRow>, RemoteError> {
            self.guard()?;
            let s = self.state.lock().unwrap();
            let mut rows: Vec<ServerRow> = s
                .rows
                .iter()
                .filter(|((u, _), r)| u == user && r.server_seq > after_seq)
                .map(|(_, r)| r.clone())
                .collect();
            rows.sort_by_key(|r| r.server_seq);
            rows.truncate(limit as usize);
            Ok(rows)
        }

        async fn touch_device(&self, _: &str, _: &str, _: &str, _: &str) -> Result<(), RemoteError> {
            self.guard()
        }
    }
}
