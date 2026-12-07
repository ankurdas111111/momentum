// Dev-only: serves real service output (fixtures.json, written by `cargo test dev_fixtures`) so
// the UI can be reviewed in a plain browser. Loaded only when VITE_MOCK_IPC=1; writes are no-ops.
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import fixtures from "./fixtures.json";

type Args = Record<string, unknown> | undefined;
const f = fixtures as unknown as Record<string, unknown> & { items: Record<string, { id: string }[]> };

// Preview the time's-up panel: open the review build with ?timeup=1.
if (typeof location !== "undefined" && new URLSearchParams(location.search).has("timeup")) {
  const today = f.get_today as { activeSession?: { plannedMinutes: number; elapsedSeconds: number } | null };
  if (today.activeSession) today.activeSession.elapsedSeconds = today.activeSession.plannedMinutes * 60 + 9;
}

// Preview the day-won card per tier: ?won=low | normal | high (every block done, no timer running).
const won = typeof location !== "undefined" ? new URLSearchParams(location.search).get("won") : null;
if (won) {
  const today = f.get_today as {
    tasks: { status: string; estimatedMinutes: number }[];
    activeSession: unknown;
    mode: string;
    highDay: boolean;
    completedMinutes: number;
    streak: { current: number };
  };
  today.tasks.forEach((t) => (t.status = "done"));
  today.activeSession = null;
  today.mode = won === "low" ? "reduced" : "full";
  today.highDay = won === "high";
  today.completedMinutes = won === "low" ? 60 : won === "high" ? 205 : 150;
  today.streak.current = 6;
  const progress = f.get_progress as { overtimeToday?: number } | undefined;
  if (progress) progress.overtimeToday = won === "high" ? 25 : 0;
}

const appInfo = {
  version: "0.1.0",
  platform: "macos",
  dataDir: "~/Library/Application Support/dev.momentum.desktop",
  schemaVersion: 1,
  launchAtLogin: false,
  notificationPermission: "granted",
  snoozedUntil: null,
  trayAvailable: true,
};
const syncStatus = {
  configured: false,
  signedIn: false,
  email: null,
  state: "disabled",
  lastSyncAt: null,
  pendingOps: 12,
  failedOps: 0,
  openConflicts: 0,
  lastError: null,
  deviceId: "3f1c2a9e-0000-4000-8000-000000000001",
};

mockWindows("main");
mockIPC((cmd: string, payload: unknown) => {
  const args = payload as Args;
  switch (cmd) {
    case "plugin:event|listen":
      return Math.floor(Math.random() * 1e6);
    case "plugin:event|unlisten":
      return null;
    case "list_items": {
      const kinds = (args?.kinds as string[]) ?? [];
      return kinds.flatMap((k) => f.items[k] ?? []);
    }
    case "get_item": {
      const all = Object.values(f.items).flat();
      return all.find((i) => i.id === args?.id) ?? f.get_item;
    }
    case "get_app_info":
      return appInfo;
    case "sync_status":
      return syncStatus;
    case "list_conflicts":
    case "list_backlog":
      return [];
    case "save_preferences":
      return args?.preferences;
    case "set_plan_step_status":
    case "reset_plan_progress":
      return null;
    case "get_my_plan":
      return f.get_my_plan;
    case "preview_plan_csv":
      return {
        rows: 67,
        tracks: [
          { track: "java", total: 11, done: 1, current: "Interfaces, abstract classes and polymorphism" },
          { track: "dsa", total: 18, done: 2, current: "Striver A2Z step 3: arrays (easy, medium, hard)" },
          { track: "lld", total: 8, done: 0, current: "Parking Lot: requirements and class diagram" },
        ],
        untouchedTracks: [],
      };
    case "get_study_setup": {
      const java = (f.items.java ?? []) as unknown as { id: string; title: string; stage: number }[];
      const cap = (f.items.capstone ?? []) as unknown as { title: string }[];
      return {
        setup: { dsaSource: "Striver's A2Z sheet", dsaPosition: "", capstoneStatus: "undecided", capstoneName: "", capstoneSummary: "", capstoneStack: "", completed: false },
        javaTopics: java.map((t, i) => ({ id: t.id, title: t.title, group: i < 9 ? "Java syntax for LLD" : i < 14 ? "Collections, generics, errors and concurrency" : "Design principles and patterns", state: t.stage === 0 ? "todo" : t.stage === 1 ? "learning" : "known" })),
        capstoneFeatures: cap.map((c) => c.title),
        suggestedCapstoneFeatures: cap.map((c) => c.title),
        capstoneNightMinutes: 0,
        nightFocusMinutes: 70,
      };
    }
    case "complete_task":
      // Preview only: report success so the completion flow (and the step moment) can be seen.
      return {};
    default:
      if (cmd in f) return f[cmd];
      console.info("[mock ipc] no-op", cmd, args);
      return null;
  }
});
