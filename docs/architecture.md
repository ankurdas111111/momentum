# Momentum architecture

Momentum is a local-first desktop app. SQLite on the device is the source of truth; Supabase is an
optional backup and multi-device sync layer. Nothing about opening the app, recording progress or
getting reminders depends on the network.

```mermaid
flowchart LR
  subgraph Webview["Webview (React + TypeScript + Vite)"]
    UI[Screens & components] --> API[src/lib/api.ts<br/>typed invoke wrappers]
  end
  subgraph Rust["Rust core (Tauri 2)"]
    CMD[commands/*<br/>thin, no rules] --> SVC[services/*<br/>planner, tasks, sessions, dsa,<br/>learning, roadmap, analytics, streaks]
    SVC --> STORE[store.rs<br/>row write + outbox in one tx]
    STORE --> DB[(SQLite<br/>WAL, migrations)]
    REM[notifications/<br/>30 s reminder loop] --> SVC
    TRAY[platform/tray.rs<br/>menu bar / tray] --> SVC
    SYNC[sync/service.rs<br/>push / merge / pull] --> DB
  end
  API -- IPC --> CMD
  SYNC -- HTTPS, user JWT + publishable key --> SB[(Supabase Postgres<br/>RLS + apply_ops RPC)]
  SYNC -- GoTrue --> AUTH[Supabase Auth]
  SYNC -. refresh token .-> KC[OS keychain]
```

## Process and ownership

| Concern | Owner | Notes |
|---|---|---|
| Screens, navigation, forms, charts | React (`src/features/*`) | Calls `api.*` only; no business rules |
| Contract types | Rust `models.rs` → ts-rs → `src/lib/bindings` | `cargo test` regenerates; CI fails if stale |
| Scheduling, mode scaling, task choice | `services/planner.rs` | Deterministic ids per (date, block) |
| Progress, evidence ladders, readiness | `services/ladder.rs`, `learning.rs`, `analytics.rs` | Independent stages require evidence |
| DSA mastery + revision dates | `services/dsa.rs`, `revision.rs` | Derived from attempts, recomputed after sync |
| Focus timer | `services/sessions.rs` | Survives restarts; capped at 4 h; never completes a task |
| Streaks & badges | `services/streaks.rs` | Minimum-target days, one forgiven miss per week |
| Reminders | `notifications/` | Pure rules + 30 s loop |
| Tray / menu bar, window lifecycle | `platform/` | Only place that knows about the OS |
| Persistence | `db/` + `store.rs` | One connection behind a mutex; never held across `.await` |
| Cloud sync + auth | `sync/` | Optional; see docs/sync.md |

## Error contract

Every command returns `Result<T, AppError>`. `AppError` serialises to `{ kind, message }`, so a
failed command rejects the JS promise; `src/lib/api.ts` rethrows it as `AppError`, and
`useAction()` shows the message as a toast. Validation messages are written for the user.

## Data model

Local tables (SQLite, `src-tauri/src/db/migrations/0001_init.sql`):

| Table | Synced | Purpose |
|---|---|---|
| `phases`, `milestones`, `milestone_deps` | no (seeded identically everywhere) | Curriculum structure and dependencies |
| `learning_items` | yes | Java concepts, LLD exercises, Spring topics, backend topics, capstone features, interview areas, with stage, ratings, checklist, evidence, links, revision dates |
| `dsa_problems`, `dsa_attempts` | yes (mastery/next review are local caches) | C++ problem log and attempt history |
| `schedule_blocks` | yes | Daily template (workday / night blocks) |
| `daily_plans`, `tasks` | yes | Mode per day, planned and manual tasks, evidence |
| `study_sessions` | yes | Focus sessions with accumulated seconds |
| `progress_events`, `achievements`, `weekly_reviews` | yes | History, badges, reflections |
| `preferences`, `meta`, `reminder_log` | no | Device settings, device id, cursor, reminder dedupe |
| `outbox`, `sync_conflicts` | no | Sync queue and conflict records |

Why one generic table on the server: the server stores a versioned JSON document per record
(`sync_records`). Schema changes therefore live in client migrations only, field-level merging maps
directly to JSON keys, and RLS covers one table. The cost is that server-side reporting needs JSON
queries or typed views; Momentum has no server-side features, so that cost is acceptable.

Seed rows, per-day plans, generated tasks, weekly reviews and achievements use deterministic UUIDv5
ids. Two devices that independently create "the plan for 7 Dec" create the same row, so sync merges
instead of duplicating. User-created rows use UUIDv7.

## AI coach (future)

Not built. The seam: a future `services/coach.rs` would read the same services, write proposals
into a separate `coach_suggestions` table (never into tasks or progress), and the UI would apply a
suggestion only after the user accepts it. No API key is needed for anything in v1.

## Linux

Nothing in the core is OS-specific. Linux support needs a `linux` bundle target, a check of the tray
backend (libayatana-appindicator) and of the keyring (`linux-native` keyutils is already enabled).
