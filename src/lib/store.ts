// Minimal data layer: every query re-runs when anything changes. SQLite is local and fast, so
// "refetch what is on screen" is simpler and more correct than a client-side cache.
import { useCallback, useEffect, useRef, useState, useSyncExternalStore } from "react";
import { listen } from "@tauri-apps/api/event";

let version = 0;
const listeners = new Set<() => void>();

export function invalidate() {
  version += 1;
  listeners.forEach((l) => l());
}

/** Current data version; reads started after a change must not reuse an older in-flight read. */
export function dataVersion(): number {
  return version;
}

function subscribe(l: () => void) {
  listeners.add(l);
  return () => listeners.delete(l);
}

export function useDataVersion() {
  return useSyncExternalStore(subscribe, () => version);
}

/** Changes made outside the webview (tray, reminders, sync) arrive as this event. */
export function listenForBackendChanges(): () => void {
  let unlisten: (() => void) | undefined;
  let cancelled = false;
  listen("momentum://changed", () => invalidate())
    .then((u) => {
      if (cancelled) u();
      else unlisten = u;
    })
    .catch(() => {
      /* not running inside Tauri (unit tests) */
    });
  return () => {
    cancelled = true;
    unlisten?.();
  };
}

export interface Query<T> {
  data: T | undefined;
  error: Error | undefined;
  loading: boolean;
  reload: () => void;
}

export function useQuery<T>(fn: () => Promise<T>, deps: unknown[] = []): Query<T> {
  const v = useDataVersion();
  const [state, setState] = useState<{ data?: T; error?: Error; loading: boolean }>({ loading: true });
  const [nonce, setNonce] = useState(0);
  const fnRef = useRef(fn);
  fnRef.current = fn;
  useEffect(() => {
    let live = true;
    setState((s) => ({ ...s, loading: true }));
    fnRef
      .current()
      .then((data) => live && setState({ data, loading: false }))
      .catch((error: Error) => live && setState((s) => ({ data: s.data, error, loading: false })));
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [v, nonce, ...deps]);
  const reload = useCallback(() => setNonce((n) => n + 1), []);
  return { data: state.data, error: state.error, loading: state.loading, reload };
}

/** Wraps a mutation: shows errors as toasts, refreshes all queries on success. */
export function useAction() {
  const [busy, setBusy] = useState(false);
  const run = useCallback(async <R,>(fn: () => Promise<R>, success?: string): Promise<R | undefined> => {
    setBusy(true);
    try {
      const r = await fn();
      invalidate();
      if (success) toast(success);
      return r;
    } catch (e) {
      toast(e instanceof Error ? e.message : String(e), "error");
      return undefined;
    } finally {
      setBusy(false);
    }
  }, []);
  return { run, busy };
}

// ---- toasts ----
export interface ToastMsg {
  id: number;
  text: string;
  kind: "info" | "error";
}
let toasts: ToastMsg[] = [];
const toastListeners = new Set<() => void>();
let nextToast = 1;

export function toast(text: string, kind: "info" | "error" = "info", ms?: number) {
  const id = nextToast++;
  toasts = [...toasts, { id, text, kind }].slice(-3);
  toastListeners.forEach((l) => l());
  setTimeout(
    () => {
      toasts = toasts.filter((t) => t.id !== id);
      toastListeners.forEach((l) => l());
    },
    ms ?? (kind === "error" ? 6000 : 3200),
  );
}

export function useToasts(): ToastMsg[] {
  return useSyncExternalStore(
    (l) => {
      toastListeners.add(l);
      return () => toastListeners.delete(l);
    },
    () => toasts,
  );
}
