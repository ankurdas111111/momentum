<div align="center">

<img src="assets/icon.svg" width="88" alt="Momentum logo" />

# Momentum

### Your interview-prep coach on the desktop. Know exactly what to study today, prove you did it, and watch the plan get done.

<p>
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white" />
  <img alt="Rust" src="https://img.shields.io/badge/Rust-backend-B7410E?logo=rust&logoColor=white" />
  <img alt="React 19" src="https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black" />
  <img alt="TypeScript" src="https://img.shields.io/badge/TypeScript-strict-3178C6?logo=typescript&logoColor=white" />
  <img alt="SQLite" src="https://img.shields.io/badge/SQLite-local--first-003B57?logo=sqlite&logoColor=white" />
  <img alt="Supabase" src="https://img.shields.io/badge/Supabase-optional%20sync-3ECF8E?logo=supabase&logoColor=white" />
  <img alt="macOS and Windows" src="https://img.shields.io/badge/macOS%20%7C%20Windows-desktop-555" />
</p>

**Local-first · offline by default · your data stays on your machine · optional encrypted-in-transit cloud sync**

<img src="docs/screenshots/today.png" alt="Momentum Today screen: a live focus session, the day split into Workday and Night blocks, a countdown to the target date and today's quests" width="100%" />

</div>

---

## Why Momentum

Preparing for a software-engineering interview while working a full-time job fails in predictable ways:
you don't know what to pick up tonight, you study without recording what you finished, and you find out
you're behind only when the interview is a week away.

Momentum turns **your own study plan** into a daily plan that fits the time you actually have, times every
session, asks for one line of evidence when you finish, and tells you honestly whether you'll make your
target date, and how many minutes a day it takes to get back on track.

> Built for an SDE-1 switch: C++ DSA, Java, Low-Level Design, Spring Boot, backend engineering and a
> payments-ledger capstone. The plan is a CSV you own, so any syllabus works.

## Highlights

| | |
|---|---|
| 🎯 **A plan for today, not a to-do list** | Your uploaded plan becomes the day's blocks: **Workday** (1 task), **Any time** (1 task), **Night** (2 tasks). Pick **Low**, **Normal** or **High** for the day and the plan resizes. Low drops the workday task and puts all the time into the night. |
| ⏱️ **Focus timer that won't let you drift** | Start, pause, stop, complete. When time is up, a full-screen panel makes you choose: complete, keep going, take a break, or **finish this step and start the next one** in the same block. |
| ➕ **Extra effort counts** | Minutes past the plan earn **double XP** and count toward the next step of that track, so extra effort finishes your plan sooner while every card keeps its full time. |
| 📍 **Steps carry over truthfully** | A step you're part-way through shows "40 of 60 min done · 20 min left" the next day, and the leftover minutes flow into the next step. The day's total never changes. |
| ✅ **Evidence, not checkboxes** | Completing asks what you produced or can now explain. Plan steps default to "continue" until the time logged nears the estimate, so the plan never moves ahead silently. |
| 📈 **Analytics that explain** | Plan % done, hours studied, projected finish date at your 7-day pace, and per-track verdicts (**Strong** / **Needs attention**) with the evidence behind them. Weekly review included. |
| 🏆 **Wins that feel like wins** | Finish the day and a mascot celebrates with you: a calm fist pump on a Low day, hops and confetti on a Normal day, a crown and fireworks on a High day. Streaks, levels and daily quests too. |
| 🔒 **Yours, offline** | SQLite on your machine is the source of truth. Cloud sync (Supabase + row-level security) is optional and off by default. JSON backup/restore and SQLite snapshots built in. |

## A tour

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/victory.jpg" alt="Day-won celebration with the mascot wearing a crown, confetti and 3 h 25 min studied" /><br/><b>Day won.</b> Tiered celebrations with the Momentum mascot, minutes counting up, bonus XP and streak.</td>
    <td width="50%"><img src="docs/screenshots/time-up.png" alt="Time's up panel offering Complete, Finish and start the next step, Keep going, Take a break, Stop" /><br/><b>Time's up.</b> A decision, not a beep: complete, roll into the next step, keep going for bonus XP, or break.</td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/plan.png" alt="My plan: Java track with done steps struck through, the current step marked On Today, and due dates" /><br/><b>My plan.</b> Every step of every track with due dates; tick or untick, restart from today, upload a new CSV.</td>
    <td><img src="docs/screenshots/analytics.png" alt="Analytics: 10% of plan done, 22 h 45 min studied, projected finish Mar 2, Java needs attention, DSA strong" /><br/><b>Analytics.</b> Where you stand, when you'll finish, and which track needs you next, with the reason.</td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/progress.png" alt="Progress page with countdown, level, XP and quests" /><br/><b>Progress.</b> Countdown to your target date, levels, XP and quests.</td>
    <td><img src="docs/screenshots/dsa.png" alt="DSA page showing plan steps for the DSA track" /><br/><b>DSA.</b> The DSA track as planned, plus a problem log with mastery stages and spaced revision.</td>
  </tr>
</table>

## How a day works

```mermaid
flowchart LR
  P[Your plan CSV<br/>track · title · minutes] --> PL[Planner<br/>fits today's time]
  L[Low / Normal / High] --> PL
  PL --> W[Workday · 1 task]
  PL --> A[Any time · 1 task]
  PL --> N[Night · 2 tasks]
  W & A & N --> F[Focus timer]
  F -->|time's up| C{Choose}
  C -->|complete| E[Evidence + minutes]
  C -->|finish step| NX[Next step starts<br/>with the leftover minutes]
  C -->|keep going| X[Double XP minutes]
  E --> AN[Analytics · streak · XP]
  NX --> AN
  X --> AN
  AN -->|all blocks done| WIN[🏆 Day won]
```

## Under the hood

```mermaid
flowchart TB
  subgraph UI["Webview · React 19 + TypeScript"]
    Pages[Today · My plan · Progress · DSA · Analytics · Settings]
  end
  subgraph Core["Rust core · Tauri 2"]
    Cmd[Typed commands<br/>ts-rs bindings]
    Svc[Services: planner · day level · plan steps · sessions · progress · analytics]
    Out[Transactional outbox]
  end
  DB[(SQLite<br/>source of truth)]
  SB[(Supabase Postgres<br/>RLS, optional)]
  Pages <-->|invoke| Cmd --> Svc --> DB
  Svc --> Out --> DB
  Out -.->|sync engine, HTTPS| SB
```

- **Rust owns all durable data.** Every write and its outbox entry commit in one SQLite transaction; the
  webview never runs SQL.
- **Contracts are generated.** Rust models export TypeScript types with `ts-rs`; CI fails if they drift.
- **Sync is optional and safe.** Idempotent operations, field-level conflict merge with one-click restore,
  publishable key only, row-level security on every table, secrets in the OS keychain.
- **Planner rules are tested.** Low/Normal/High resizing, step carry-over, extra-time credit and
  "finish and start the next step" all have regression tests.

## Getting started

**Requirements:** Node 20+, pnpm 10, Rust stable. macOS needs the Xcode Command Line Tools; Windows needs
the Microsoft C++ Build Tools and WebView2 (preinstalled on Windows 10/11). See the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```bash
git clone https://github.com/ankurdas111111/momentum.git
cd momentum
pnpm install
pnpm tauri dev        # Vite on :1420 + the Rust app, hot reload on both sides
```

### Bring your own plan

Momentum ships with a sample plan. To use your own, open **My plan → Upload plan…** and pick a CSV:

```csv
track,title,minutes,notes
java,"Classes, constructors, encapsulation",60,Rebuild a Wallet class from a blank editor
dsa,Binary search on arrays and on the answer,90,
lld,Parking lot: entities and responsibilities,120,
```

Required columns: `track`, `title`. Optional: `minutes`, `notes`, `step` (order), `status` (`todo` /
`doing` / `done`). Tracks: `dsa`, `java`, `lld`, `spring`, `backend`, `capstone`, `interview`, `other`.
Re-uploading keeps your finished steps. **Plan setup** saves the sample CSV for you to edit; set your target
date in **Progress**.

## Test

```bash
cd src-tauri
cargo test --lib                        # 162 Rust tests: planner, sync engine, backup, analytics…
cargo clippy --all-targets -- -D warnings
cd ..
pnpm typecheck && pnpm test             # strict TypeScript + 28 Vitest UI tests
supabase/tests/run_local.sh             # SQL migration, RLS and apply_ops on a throwaway Postgres
```

CI (`.github/workflows/ci.yml`) runs the same checks and builds unsigned installers on **macOS** and
**Windows**, plus the SQL tests on Linux.

## Build installers

```bash
pnpm tauri build
```

| Platform | Output | Notes |
|---|---|---|
| macOS | `bundle/macos/Momentum.app`, `bundle/dmg/*.dmg` | Unsigned builds open with right-click → Open. Signing + notarization need a Developer ID ([guide](https://v2.tauri.app/distribute/sign/macos/)). |
| Windows | `bundle/nsis/*-setup.exe`, `bundle/msi/*.msi` | Build on Windows or CI. WebView2 is bootstrapped if missing ([signing guide](https://v2.tauri.app/distribute/sign/windows/)). |

## Optional cloud sync

1. Create a Supabase project (start with a dev project).
2. Apply `supabase/migrations/20261205000000_momentum_sync.sql` (`supabase db push` or the SQL editor).
3. In **Settings → Sync**, enter the project URL and the **publishable (anon) key**. Never the
   service_role key.
4. Sign up or sign in, then do the same on your second device with the same account.

## Your data

- Database: `momentum.sqlite3` in the app data folder (**Settings → About** shows the path).
- Logs: `logs/momentum.log` next to it (`MOMENTUM_LOG=debug` for more detail).
- Backups: **Settings → Backup** exports JSON (including your uploaded plan) or a SQLite snapshot.

## Develop the UI in a browser

```bash
VITE_MOCK_IPC=1 pnpm dev
```

Serves the UI with IPC answered from `src/dev/fixtures.json` (real service output, regenerated by
`MOMENTUM_WRITE_FIXTURES=1 cargo test --lib dev_fixtures`). Writes are no-ops. Handy switches:
`?timeup=1` (time's-up panel) and `?won=low|normal|high` (day-won celebration).

## Project layout

```
src/                 React app: features/{today,focus,plan,progress,dsa,analytics,settings,…}
src/components/      Shared UI, including the mascot
src/lib/bindings/    TypeScript types generated from Rust
src-tauri/src/       Rust core: commands/, services/, sync/, db/, notifications/, platform/
supabase/            Postgres migration + SQL tests for sync
docs/                Architecture, sync protocol, platform notes, design research, screenshots
```

## Status

| Check | Result |
|---|---|
| Rust tests · clippy | 162 passed · clean |
| TypeScript strict · Vitest | clean · 28 passed |
| Supabase sync against a real project | sign-up, sign-in, refresh, two-device convergence, conflicts, replay and RLS isolation passed |
| macOS dev build (`pnpm tauri dev`) | runs |
| Windows | configured in CI; not yet run on a real Windows machine |

**Not done yet:** code signing, notarization and auto-update; Supabase Realtime (sync polls every 3 minutes
and after changes); deep-link sign-in; Linux packaging; purging server tombstones.

## Docs

- [`docs/architecture.md`](docs/architecture.md): layers, ownership, data model
- [`docs/sync.md`](docs/sync.md): sync protocol, conflict policy, security, what is tested
- [`docs/platform-notes.md`](docs/platform-notes.md): macOS vs Windows behaviour
- [`docs/design-research.md`](docs/design-research.md): references behind the UI decisions

<div align="center">

**Show up. Log it. Finish the plan.** 🚀

</div>
