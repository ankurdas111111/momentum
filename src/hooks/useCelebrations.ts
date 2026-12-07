import { useEffect, useRef } from "react";
import { api } from "../lib/api";
import { confetti } from "../lib/confetti";
import { toast, useDataVersion } from "../lib/store";

const SEEN_KEY = "momentum.seenAchievements";

function loadSeen(): Set<string> | null {
  try {
    const raw = localStorage.getItem(SEEN_KEY);
    return raw ? new Set(JSON.parse(raw) as string[]) : null;
  } catch {
    return null;
  }
}

function saveSeen(ids: Set<string>) {
  try {
    localStorage.setItem(SEEN_KEY, JSON.stringify([...ids].slice(-500)));
  } catch {
    /* storage unavailable: celebrations may repeat once, harmless */
  }
}

/** Confetti + a toast when a new achievement (badge, milestone, independent step) is earned. */
export function useCelebrations(enabled: boolean) {
  const version = useDataVersion();
  const seenRef = useRef<Set<string> | null>(loadSeen());
  useEffect(() => {
    let live = true;
    api
      .listAchievements()
      .then((list) => {
        if (!live) return;
        const seen = seenRef.current;
        if (seen === null) {
          // First run on this device: everything existing counts as already celebrated.
          seenRef.current = new Set(list.map((a) => a.id));
          saveSeen(seenRef.current);
          return;
        }
        const fresh = list.filter((a) => !seen.has(a.id));
        if (fresh.length === 0) return;
        fresh.forEach((a) => seen.add(a.id));
        saveSeen(seen);
        const top = fresh[0];
        if (top) toast(top.title);
        if (enabled) confetti();
      })
      .catch(() => {
        /* achievements are non-critical */
      });
    return () => {
      live = false;
    };
  }, [version, enabled]);
}
