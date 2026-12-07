import { createContext, useContext } from "react";
import type { IconName } from "../components/Icon";
import type { DsaFilter, Task } from "../lib/types";

export type Route = "today" | "plan" | "progress" | "roadmap" | "dsa" | "learning" | "spring" | "capstone" | "analytics" | "settings";

/** Plan-first order (audit 2026-12-07): your own plan's screens, then Momentum's built-in topics. */
export const NAV: { route: Route; label: string; icon: IconName; builtIn?: boolean }[] = [
  { route: "today", label: "Today", icon: "today" },
  { route: "plan", label: "My plan", icon: "check" },
  { route: "progress", label: "Progress", icon: "target" },
  { route: "dsa", label: "DSA", icon: "dsa" },
  { route: "analytics", label: "Analytics", icon: "analytics" },
  { route: "roadmap", label: "Roadmap", icon: "roadmap", builtIn: true },
  { route: "learning", label: "Java & LLD", icon: "java", builtIn: true },
  { route: "spring", label: "Spring Boot", icon: "spring", builtIn: true },
  { route: "capstone", label: "Capstone", icon: "capstone", builtIn: true },
  { route: "settings", label: "Settings", icon: "settings" },
];

/** Optional hints a page can read when opened from elsewhere (e.g. Today -> DSA "due"). */
export interface NavParams {
  dsaFilter?: DsaFilter;
  itemId?: string;
  problemId?: string;
  tab?: string;
}

export interface AppCtx {
  route: Route;
  params: NavParams;
  go: (route: Route, params?: NavParams) => void;
  /** Opens the "complete with evidence" dialog for a task. `startNext`: plan steps carry on with the next
   *  step and its timer straight after (owner request 2026-12-08). */
  complete: (task: Task, opts?: { startNext?: boolean }) => void;
}

export const AppContext = createContext<AppCtx>({
  route: "today",
  params: {},
  go: () => {},
  complete: () => {},
});

export const useApp = () => useContext(AppContext);
