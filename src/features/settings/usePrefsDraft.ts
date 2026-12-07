import { useCallback, useEffect, useState, useRef } from "react";
import { api } from "../../lib/api";
import { useAction, useQuery, type Query } from "../../lib/store";
import type { Preferences } from "../../lib/types";

const same = (a: Preferences | null, b: Preferences | null) => JSON.stringify(a) === JSON.stringify(b);

export interface PrefsDraft {
  query: Query<Preferences>;
  /** Draft if there are unsaved edits, otherwise the last persisted value. */
  prefs: Preferences | null;
  dirty: boolean;
  busy: boolean;
  edit: (fn: (p: Preferences) => Preferences) => void;
  /** Saves the whole draft. */
  save: (message?: string) => Promise<void>;
  /** Applies `fn` to the persisted value and saves at once; unsaved edits elsewhere stay unsaved. */
  saveNow: (fn: (p: Preferences) => Preferences, message?: string) => Promise<void>;
  discard: () => void;
}

/** Draft kept for the app session only (never written to disk). */
let unsavedDraft: Preferences | null = null;

export function usePrefsDraft(): PrefsDraft {
  const query = useQuery(() => api.getPreferences());
  const { run, busy } = useAction();
  const [persisted, setPersisted] = useState<Preferences | null>(null);
  const latest = useRef<Preferences | null>(null);
  // Unsaved edits survive leaving Settings and coming back (review 2026-12-08).
  const [draft, setDraft] = useState<Preferences | null>(() => unsavedDraft);
  useEffect(() => {
    unsavedDraft = draft;
  }, [draft]);

  useEffect(() => {
    if (query.data) setPersisted(query.data);
  }, [query.data]);

  const edit = useCallback(
    (fn: (p: Preferences) => Preferences) => {
      setDraft((d) => {
        const base = d ?? persisted;
        return base ? fn(base) : d;
      });
    },
    [persisted],
  );

  const afterSave = (saved: Preferences) => {
    latest.current = saved;
    setPersisted(saved);
    setDraft((d) => (d && same(d, saved) ? null : d));
  };

  const save = async (message = "Settings saved.") => {
    if (!draft) return;
    const saved = await run(() => api.savePreferences(draft), message);
    if (saved) afterSave(saved);
  };

  const saveNow = async (fn: (p: Preferences) => Preferences, message?: string) => {
    const base = latest.current ?? persisted;
    if (!base) return;
    // Two quick changes (theme, then text size) must both land: build on the last one sent, not on
    // the value from before it returned (review 2026-12-08).
    const next = fn(base);
    latest.current = next;
    const saved = await run(() => api.savePreferences(next), message);
    if (!saved) {
      latest.current = null;
      return;
    }
    latest.current = saved;
    setPersisted(saved);
    // Keep any unsaved edits, re-applying this change on top so the draft does not undo it.
    setDraft((d) => {
      if (!d) return null;
      const merged = fn(d);
      return same(merged, saved) ? null : merged;
    });
  };

  const prefs = draft ?? persisted;
  return { query, prefs, dirty: draft !== null && !same(draft, persisted), busy, edit, save, saveNow, discard: () => setDraft(null) };
}
