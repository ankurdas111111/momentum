import { useRef } from "react";
import type { ActiveSession } from "../lib/types";
import { useNow } from "./useNow";

/** Live elapsed seconds for the running session, ticking locally between backend refreshes.
 *  Shared by the focus bar and Today's live card so both always show the same time. The baseline is taken
 *  during render (not in an effect) so the very first frame already shows the right time, not 00:00. */
export function useSessionClock(s: ActiveSession | null | undefined) {
  const key = `${s?.id ?? ""}|${s?.elapsedSeconds ?? 0}|${s?.state ?? ""}`;
  const base = useRef({ key: "", at: 0, elapsed: 0 });
  if (base.current.key !== key) base.current = { key, at: Date.now(), elapsed: s?.elapsedSeconds ?? 0 };
  const running = s?.state === "running";
  const now = useNow(running);
  const elapsed = base.current.elapsed + (running ? Math.max(0, Math.floor((now - base.current.at) / 1000)) : 0);
  const planned = (s?.plannedMinutes ?? 0) * 60;
  return { running, elapsed, planned, over: !!s && planned > 0 && elapsed >= planned };
}
