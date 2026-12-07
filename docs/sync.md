# Sync and conflict resolution

Sync is optional. Without a Supabase project or an account, Momentum is a complete offline app.

## Protocol

1. **Transactional outbox.** Every synced write goes through `store.rs`, which updates the row and
   appends an `outbox` op in the same SQLite transaction. Ops carry: `op_id` (idempotency key),
   entity + id, `upsert`/`delete`, the changed fields (`payload`), the values those fields had
   before the edit (`base`), and `base_version` (the server version the edit was based on).
   Consecutive pending edits to one row coalesce (newest values, earliest base).
   A row that was never uploaded sends its full content on first upload.
2. **Push** (`sync/engine.rs`): pending ops for the signed-in user, 50 per call, to the
   `apply_ops` RPC. Per op the server returns `applied` / `duplicate` (already applied: safe replay
   after a crash) / `conflict` (base_version is stale; the current server row is returned) /
   `rejected` (kept locally as `failed`, shown in Settings).
3. **Pull**: rows with `server_seq` greater than the cursor (minus an overlap of 200 so rows whose
   transaction committed late are not missed), 500 per page, applied in one SQLite transaction per
   page. Rows with unpushed local ops are skipped; the push meets them as conflicts.
4. **Derived data** (DSA mastery, next revision) is recomputed locally after pulled attempts.
5. **Schedule**: on start, 3 s after a local change, every 3 minutes, and on "Sync now".
   Offline: exponential backoff (15 s doubling to 15 min, with jitter). Expired access token:
   refresh once and retry. Revoked refresh token: signed out, local data kept.

## Conflict policy (field-level three-way merge)

For an op that hit a newer server version, per field in the op:

| Situation | Result |
|---|---|
| Local value equals server value | nothing to do |
| Field not edited on this device (local == base) | server value stands |
| Server still has the base value | local edit wins, re-pushed against the new version |
| Both changed the field | **server wins**, local value saved in `sync_conflicts` |
| Edit here, deleted elsewhere | stays deleted, local edit saved as a conflict |
| Deleted here, edited elsewhere | delete goes through, server copy saved as a conflict |

Every conflict appears in Settings → Sync with both values and one-click "Keep synced" or "Use this
device's". Choosing the local value is written as a normal edit, so it syncs like any other change.
Nothing local is dropped without a conflict record. Not naive last-write-wins: ordering comes from
server versions, never from client clocks.

## Accounts and devices

- A device's local data belongs to one account. Signing in with a different account on a device
  that is already linked is refused (export a backup, then restore after signing out).
- Work done before the first sign-in is queued and uploaded on first sign-in.
- Each install has a device id; `touch_device` records platform, app version and last seen.

## Security

- The app holds only the Supabase URL and the publishable (anon) key. No service_role key.
- Auth runs in Rust (GoTrue email + password). The refresh token is stored in the OS keychain
  (macOS Keychain / Windows Credential Manager); the access token lives in memory; neither is
  exposed to the webview.
- Every table has RLS (`user_id = auth.uid()`), primary keys include `user_id`, clients cannot
  hard-delete, and `apply_ops` is `SECURITY INVOKER` so RLS applies inside it.

## What is tested

- Rust (`cargo test`, fake server with the same per-op semantics): two devices edit different
  fields offline and converge; same-field conflict is recorded; crash between server apply and
  local mark-done replays idempotently; delete vs edit; offline queue then recovery; account switch
  refused and pre-sign-in work queued; pulled attempts recompute mastery; two devices generating
  the same day's plan produce no duplicates.
- SQL (`supabase/tests/run_local.sh`, throwaway Postgres): RLS isolation between users, anon has no
  access, idempotent replay, stale-version conflict, entity mismatch rejected, tombstones, a bad op
  does not fail its batch, monotonic server_seq, device upsert, migration re-runnable.
- **Not tested here:** the HTTP glue against a live Supabase project (no project or `supabase start`
  on this machine). Do that once against a dev project before relying on sync (see README).

## Retention

`done` outbox rows are pruned after 30 days. Server tombstones are kept; purging them needs every
device's cursor past them (not implemented; tombstones are small). `applied_ops` can be pruned
after 90 days with a scheduled job if it grows.
