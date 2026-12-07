//! End-to-end sync against a real Supabase project. Skipped unless both env vars are set:
//! MOMENTUM_LIVE_SUPABASE_URL, MOMENTUM_LIVE_SUPABASE_KEY (publishable key only).
//! Creates two throwaway accounts; delete them in the dashboard afterwards (rows cascade).

use serde_json::Value;

use crate::db::Db;
use crate::fields;
use crate::models::ItemPatch;
use crate::services::learning;
use crate::store::{self, read_row};
use crate::sync::auth::{AuthClient, Session};
use crate::sync::engine::{counts, link_account, sync_once};
use crate::sync::remote::{http_client, OpRequest, Remote, SupabaseRemote};
use crate::util::{new_id, parse_date};

fn obj(v: Value) -> serde_json::Map<String, Value> {
    v.as_object().cloned().unwrap()
}

fn device(s: &Session) -> Db {
    let db = Db::open_in_memory().unwrap();
    db.read(|c| link_account(c, &s.user_id, &s.email)).unwrap();
    db
}

fn item_id(db: &Db) -> String {
    db.read(|c| Ok(c.query_row("SELECT id FROM learning_items WHERE slug = 'java-generics'", [], |r| r.get(0))?)).unwrap()
}

fn field(db: &Db, table: &str, id: &str, col: &str) -> Value {
    db.read(|c| Ok(read_row(c, table, id, &[col])?.unwrap().0[col].clone())).unwrap()
}

fn patch(db: &Db, id: &str, p: ItemPatch) {
    db.tx(|tx| learning::update(tx, id, &p, parse_date("2026-12-05").unwrap())).unwrap();
}

#[tokio::test]
async fn live_supabase_end_to_end() {
    let (Ok(url), Ok(key)) = (std::env::var("MOMENTUM_LIVE_SUPABASE_URL"), std::env::var("MOMENTUM_LIVE_SUPABASE_KEY")) else {
        eprintln!("skipped: MOMENTUM_LIVE_SUPABASE_URL / _KEY not set");
        return;
    };
    let http = http_client();
    let auth = AuthClient { http: &http, url: &url, publishable_key: &key };
    let remote = SupabaseRemote { http: http.clone(), url: url.clone(), publishable_key: key.clone() };
    let run = &new_id()[..8];
    let pw = format!("Mtm-{}-pw!", new_id());

    // 1. Accounts.
    let mut sessions = Vec::new();
    for who in ["a", "b"] {
        let email = format!("momentum-live-{run}-{who}@example.com");
        let s = auth.sign_up(&email, &pw).await.expect("sign up").expect("autoconfirm must be on");
        println!("signed up {email} -> {}", s.user_id);
        sessions.push(s);
    }
    let (sa, sb) = (sessions.remove(0), sessions.remove(0));
    let signed_in = auth.sign_in(&sa.email, &pw).await.expect("sign in");
    assert_eq!(signed_in.user_id, sa.user_id);
    let refreshed = auth.refresh(&signed_in.refresh_token).await.expect("refresh");
    assert_eq!(refreshed.user_id, sa.user_id);
    println!("ok: sign-in and token refresh");
    let ta = refreshed.access_token.as_str();
    remote.touch_device(ta, &new_id(), "macos", "0.1.0-live").await.expect("touch_device");

    // 2. Two devices of A, different fields edited offline, converge.
    let (a1, a2) = (device(&sa), device(&sa));
    let id = item_id(&a1);
    let pid = new_id();
    a1.tx(|tx| store::insert(tx, "dsa_problems", &pid, fields! {"title" => "Two Sum (live)", "pattern" => "Hashing", "difficulty" => "easy"})).unwrap();
    patch(&a1, &id, ItemPatch { notes: Some("from A1".into()), ..Default::default() });
    patch(&a2, &id, ItemPatch { mistakes: Some("from A2".into()), ..Default::default() });
    let r1 = sync_once(&a1, &remote, ta, &sa.user_id).await.expect("a1 sync");
    let r2 = sync_once(&a2, &remote, ta, &sa.user_id).await.expect("a2 sync");
    sync_once(&a1, &remote, ta, &sa.user_id).await.expect("a1 resync");
    println!("a1 {r1:?}\na2 {r2:?}");
    assert_eq!(r2.conflicts, 0);
    for db in [&a1, &a2] {
        assert_eq!(field(db, "learning_items", &id, "notes"), "from A1");
        assert_eq!(field(db, "learning_items", &id, "mistakes"), "from A2");
        assert_eq!(db.read(counts).unwrap(), (0, 0, 0), "outbox drained");
    }
    assert_eq!(field(&a2, "dsa_problems", &pid, "title"), "Two Sum (live)");
    println!("ok: two devices converged, problem reached device 2");

    // 3. Same field edited on both: server value wins, local kept as a conflict.
    patch(&a1, &id, ItemPatch { notes: Some("A1 first".into()), ..Default::default() });
    patch(&a2, &id, ItemPatch { notes: Some("A2 offline".into()), ..Default::default() });
    sync_once(&a1, &remote, ta, &sa.user_id).await.unwrap();
    let r = sync_once(&a2, &remote, ta, &sa.user_id).await.unwrap();
    assert_eq!(r.conflicts, 1);
    assert_eq!(field(&a2, "learning_items", &id, "notes"), "A1 first");
    println!("ok: same-field conflict recorded, server value kept");

    // 4. Replaying an already-applied op is a duplicate, not a second write.
    let op = OpRequest { op_id: new_id(), entity: "dsa_problems".into(), id: new_id(), op: "upsert".into(), patch: obj(serde_json::json!({"title": "Replay", "pattern": "Hashing", "difficulty": "easy"})), base_version: None };
    let first = remote.apply_ops(ta, vec![op.clone()]).await.unwrap();
    let again = remote.apply_ops(ta, vec![op]).await.unwrap();
    println!("replay: {:?} then {:?}", first[0].status, again[0].status);
    assert_eq!(again[0].status, "duplicate");

    // 5. Isolation: B sees none of A's rows and cannot touch them.
    let tb = sb.access_token.as_str();
    assert!(remote.pull(tb, 0, 500).await.unwrap().is_empty(), "B must not see A's rows");
    let hijack = OpRequest { op_id: new_id(), entity: "dsa_problems".into(), id: pid.clone(), op: "upsert".into(), patch: obj(serde_json::json!({"title": "hijacked"})), base_version: Some(1) };
    let res = remote.apply_ops(tb, vec![hijack]).await;
    println!("B writing A's id: {res:?}");
    let a_rows = remote.pull(ta, 0, 500).await.unwrap();
    let row = a_rows.iter().find(|r| r.id == pid).expect("A's problem on server");
    assert_eq!(row.data["title"], "Two Sum (live)", "A's row unchanged by B");
    assert!(remote.pull(tb, 0, 500).await.unwrap().iter().all(|r| r.id != pid || r.data["title"] != "Two Sum (live)"));
    println!("ok: RLS isolation ({} rows for A, B cannot read or change them)", a_rows.len());

    for s in [&refreshed, &sb] {
        let _ = auth.sign_out(&s.access_token).await;
    }
    println!("test accounts: {} {}", sa.email, sb.email);
}
