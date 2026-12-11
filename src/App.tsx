import { lazy, Suspense, useCallback, useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { AppContext, NAV, type NavParams, type Route } from "./app/nav";
import { Icon } from "./components/Icon";
import { PageSkeleton, Toasts } from "./components/Display";
import { CoachPromptButton } from "./features/focus/CoachPromptButton";
import { FocusBar } from "./features/focus/FocusBar";
import { CompleteDialog } from "./features/today/CompleteDialog";
import { TodayPage } from "./features/today/TodayPage";
import { DayLevelSwitch } from "./features/today/DayLevelSwitch";
import { SyncIndicator } from "./features/settings/SyncIndicator";
import { Celebrations } from "./features/progress/widgets";
import { StepMoment } from "./features/progress/StepMoment";
import { useCelebrations } from "./hooks/useCelebrations";
import { useTextPrefs, useTheme } from "./hooks/useTheme";
import { api } from "./lib/api";
import { MOD_KEY, setDayEnd } from "./lib/format";
import { listenForBackendChanges, toast, useQuery } from "./lib/store";
import type { Task } from "./lib/types";
import { BrandMark } from "./components/BrandMark";

const PlanPage = lazy(() => import("./features/plan/PlanPage"));
const RoadmapPage = lazy(() => import("./features/roadmap/RoadmapPage"));
const DsaPage = lazy(() => import("./features/dsa/DsaPage"));
const LearningPage = lazy(() => import("./features/learning/LearningPage"));
const SpringPage = lazy(() => import("./features/learning/SpringPage"));
const CapstonePage = lazy(() => import("./features/learning/CapstonePage"));
const ProgressPage = lazy(() => import("./features/progress/ProgressPage"));
const AnalyticsPage = lazy(() => import("./features/analytics/AnalyticsPage"));
const SettingsPage = lazy(() => import("./features/settings/SettingsPage"));

function Page({ route }: { route: Route }) {
  switch (route) {
    case "today":
      return <TodayPage />;
    case "plan":
      return <PlanPage />;
    case "progress":
      return <ProgressPage />;
    case "roadmap":
      return <RoadmapPage />;
    case "dsa":
      return <DsaPage />;
    case "learning":
      return <LearningPage />;
    case "spring":
      return <SpringPage />;
    case "capstone":
      return <CapstonePage />;
    case "analytics":
      return <AnalyticsPage />;
    case "settings":
      return <SettingsPage />;
  }
}

export default function App() {
  const [route, setRoute] = useState<Route>("today");
  const [params, setParams] = useState<NavParams>({});
  const [completing, setCompletingState] = useState<{ task: Task; startNext: boolean } | null>(null);
  const setCompleting = useCallback((task: Task | null, opts?: { startNext?: boolean }) => setCompletingState(task ? { task, startNext: !!opts?.startNext } : null), []);
  const prefs = useQuery(() => api.getPreferences());
  // Keep the frontend's "today" on the same day boundary as the app (Settings > Profile & capacity).
  setDayEnd(prefs.data?.dayEnd);
  const myPlan = useQuery(() => api.getMyPlan());
  const [libraryOpen, setLibraryOpen] = useState<boolean | null>(() => {
    try {
      const v = localStorage.getItem("navBuiltInOpen");
      return v === null ? null : v === "1";
    } catch {
      return null;
    }
  });
  const today = useQuery(() => api.getToday());
  useTheme(prefs.data?.theme ?? "system");
  useTextPrefs(prefs.data?.textBump ?? 2, prefs.data?.font ?? "system");
  useCelebrations(prefs.data?.celebrations ?? true);

  const go = useCallback((r: Route, p: NavParams = {}) => {
    setRoute(r);
    setParams(p);
    document.querySelector(".content")?.scrollTo({ top: 0 });
  }, []);

  useEffect(() => listenForBackendChanges(), []);

  // Tray: "Complete current task…" opens the evidence dialog for the timed task.
  useEffect(() => {
    let un: (() => void) | undefined;
    let cancelled = false;
    listen("momentum://complete-active", async () => {
      const t = await api.getToday();
      const id = t.activeSession?.taskId;
      const task = t.tasks.find((x) => x.id === id);
      if (task) setCompleting(task);
    })
      .then((u) => (cancelled ? u() : (un = u)))
      .catch(() => {});
    return () => {
      cancelled = true;
      un?.();
    };
  }, []);

  // Every reminder also appears in the window, so it is seen even if OS notifications are off.
  useEffect(() => {
    let un: (() => void) | undefined;
    let cancelled = false;
    listen<{ key: string; title: string; body: string }>("momentum://reminder", (e) => {
      toast(`${e.payload.title}. ${e.payload.body}`, "info", 12000);
    })
      .then((u) => (cancelled ? u() : (un = u)))
      .catch(() => {});
    return () => {
      cancelled = true;
      un?.();
    };
  }, []);

  // Cmd/Ctrl + 1..9 switch sections; 0 opens Settings (the tenth).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey) || e.altKey || e.shiftKey || !/^[0-9]$/.test(e.key)) return;
      // Not behind an open dialog: the page would change while the dialog stays (review 2026-12-08).
      if (document.querySelector('[aria-modal="true"]')) return;
      const n = Number(e.key);
      const item = n === 0 ? NAV.find((x) => x.route === "settings") : NAV[n - 1];
      if (item) {
        e.preventDefault();
        go(item.route);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [go]);

  const ctx = useMemo(() => ({ route, params, go, complete: setCompleting }), [route, params, go, setCompleting]);
  const main = NAV.filter((n) => n.route !== "settings" && !n.builtIn);
  const builtIn = NAV.filter((n) => n.builtIn);
  // With an uploaded plan the built-in topics are reference material: folded unless opened (choice remembered).
  const hasPlan = (myPlan.data?.steps.length ?? 0) > 0;
  const showBuiltIn = libraryOpen ?? (!hasPlan || builtIn.some((n) => n.route === route));
  const navButton = (n: (typeof NAV)[number]) => {
    const i = NAV.indexOf(n);
    return (
      <button key={n.route} className="nav-item" data-route={n.route} aria-current={route === n.route ? "page" : undefined} onClick={() => go(n.route)}>
        <span className="nav-icon" aria-hidden>
          <Icon name={n.icon} size={17} />
        </span>
        <span>{n.label}</span>
        {n.route === "dsa" && dueCount > 0 && route !== "dsa" ? (
          <span className="nav-badge num" aria-label={`${dueCount} problems due for revision`}>
            {dueCount}
          </span>
        ) : (
          <span className="kbd">
            {MOD_KEY}
            {i + 1}
          </span>
        )}
      </button>
    );
  };
  const settings = NAV.find((n) => n.route === "settings");
  const dueCount = today.data?.dsaDue ?? 0;

  return (
    <AppContext.Provider value={ctx}>
      <div className="shell">
        <button type="button" className="skip-link" onClick={() => document.getElementById("content")?.focus()}>
          Skip to main content
        </button>
        <nav className="sidebar" aria-label="Sections">
          <div className="brand">
            <BrandMark />
            Momentum
          </div>
          <DayLevelSwitch />
          {main.map(navButton)}
          <button
            type="button"
            className="nav-group"
            aria-expanded={showBuiltIn}
            onClick={() => {
              const next = !showBuiltIn;
              setLibraryOpen(next);
              try {
                localStorage.setItem("navBuiltInOpen", next ? "1" : "0");
              } catch {
                /* storage unavailable: keep the choice for this session only */
              }
            }}
          >
            <Icon name={showBuiltIn ? "chevronDown" : "chevronRight"} size={12} />
            Built-in topics
          </button>
          {showBuiltIn && builtIn.map(navButton)}
          <div className="sidebar-foot">
            <CoachPromptButton />
            <SyncIndicator onOpen={() => go("settings", { tab: "sync" })} />
            {settings && (
              <button className="nav-item" data-route="settings" aria-current={route === "settings" ? "page" : undefined} onClick={() => go("settings")}>
                <span className="nav-icon" aria-hidden>
                  <Icon name="settings" size={17} />
                </span>
                <span>Settings</span>
                <span className="kbd">
                  {MOD_KEY}0
                </span>
              </button>
            )}
          </div>
        </nav>
        <div className="main">
          <main className="content" id="content" tabIndex={-1}>
            <div className="page" key={route}>
              <Suspense fallback={<PageSkeleton />}>
                <Page route={route} />
              </Suspense>
            </div>
          </main>
          <FocusBar />
        </div>
      </div>
      {completing && (
        <CompleteDialog key={completing.task.id} task={completing.task} startNext={completing.startNext} onClose={() => setCompleting(null)} />
      )}
      <Celebrations enabled={prefs.data?.celebrations ?? true} />
      <StepMoment enabled={prefs.data?.celebrations ?? true} />
      <Toasts />
    </AppContext.Provider>
  );
}
