import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Icon } from "../../components/Icon";
import { api } from "../../lib/api";
import type { SyncStatus } from "../../lib/types";

const LABEL: Record<string, string> = {
  disabled: "Local only",
  signed_out: "Sync signed out",
  idle: "Synced",
  syncing: "Syncing…",
  offline: "Offline, will retry",
  error: "Sync needs attention",
};

export function SyncIndicator({ onOpen }: { onOpen: () => void }) {
  const [status, setStatus] = useState<SyncStatus | null>(null);
  useEffect(() => {
    let un: (() => void) | undefined;
    let cancelled = false;
    api.syncStatus().then((s) => !cancelled && setStatus(s)).catch(() => {});
    listen<SyncStatus>("momentum://sync", (e) => setStatus(e.payload))
      .then((u) => (cancelled ? u() : (un = u)))
      .catch(() => {});
    return () => {
      cancelled = true;
      un?.();
    };
  }, []);
  if (!status) return null;
  const problem = status.state === "error" || status.openConflicts > 0 || status.failedOps > 0;
  const text =
    status.openConflicts > 0
      ? `${status.openConflicts} sync conflict${status.openConflicts === 1 ? "" : "s"}`
      : status.state === "idle" && status.pendingOps > 0
        ? `${status.pendingOps} change${status.pendingOps === 1 ? "" : "s"} to sync`
        : (LABEL[status.state] ?? status.state);
  return (
    <button className="nav-item small" onClick={onOpen} title={status.lastError ?? undefined}>
      <Icon name={status.state === "offline" || status.state === "disabled" ? "cloudOff" : "cloud"} />
      <span style={problem ? { color: "var(--warn)" } : undefined}>{text}</span>
    </button>
  );
}
