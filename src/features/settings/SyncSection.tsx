import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Button } from "../../components/Button";
import { Confirm } from "../../components/Dialog";
import { Badge, ErrorState } from "../../components/Display";
import { Field, TextInput } from "../../components/Form";
import { api } from "../../lib/api";
import { useAction, useQuery } from "../../lib/store";
import type { Preferences, SyncStatus } from "../../lib/types";
import { ConflictList } from "./ConflictList";
import { SectionShell } from "./SectionShell";
import type { PrefsDraft } from "./usePrefsDraft";

const STATE_LABEL: Record<string, string> = {
  disabled: "Local only",
  signed_out: "Signed out",
  idle: "Up to date",
  syncing: "Syncing…",
  offline: "Offline, will retry",
  error: "Needs attention",
};

function lastSync(at: string | null): string {
  if (!at) return "Never";
  const d = new Date(at);
  return Number.isNaN(d.getTime()) ? at : d.toLocaleString();
}

function useSyncStatus() {
  const q = useQuery(() => api.syncStatus());
  const [live, setLive] = useState<SyncStatus | null>(null);
  useEffect(() => setLive(null), [q.data]);
  useEffect(() => {
    let un: (() => void) | undefined;
    let cancelled = false;
    listen<SyncStatus>("momentum://sync", (e) => setLive(e.payload))
      .then((u) => (cancelled ? u() : (un = u)))
      .catch(() => {});
    return () => {
      cancelled = true;
      un?.();
    };
  }, []);
  return { ...q, status: live ?? q.data };
}

function Connection({ pd, prefs }: { pd: PrefsDraft; prefs: Preferences }) {
  const [url, setUrl] = useState(prefs.sync.url);
  const [key, setKey] = useState(prefs.sync.publishableKey);
  const dirty = url !== prefs.sync.url || key !== prefs.sync.publishableKey;
  return (
    <div className="panel settings-card">
      <h3>Supabase project</h3>
      <p className="small muted" style={{ marginBottom: "var(--space-3)" }}>
        Sync is optional and the app works fully offline. If you use it, your data is copied to your own Supabase project.
      </p>
      <div className="form-grid">
        <Field label="Project URL" className="span-2">
          {(id) => <TextInput id={id} value={url} onChange={(e) => setUrl(e.target.value)} placeholder="https://your-project.supabase.co" autoComplete="off" spellCheck={false} />}
        </Field>
        <Field label="Publishable (anon) key" className="span-2">
          {(id) => <TextInput id={id} value={key} onChange={(e) => setKey(e.target.value)} autoComplete="off" spellCheck={false} />}
        </Field>
      </div>
      <p className="warn-note" style={{ marginTop: "var(--space-3)" }}>
        Never paste the service_role key. Only the publishable (anon) key belongs in a desktop app.
      </p>
      <div className="settings-actions">
        <Button
          variant="primary"
          disabled={!dirty || pd.busy}
          onClick={() => void pd.saveNow((p) => ({ ...p, sync: { url: url.trim(), publishableKey: key.trim() } }), "Connection saved.")}
        >
          Save connection
        </Button>
      </div>
    </div>
  );
}

function SignIn({ configured }: { configured: boolean }) {
  const { run, busy } = useAction();
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const ready = configured && email.trim().length > 3 && password.length > 0;
  const go = async (create: boolean) => {
    const r = await run(() => api.syncSignIn({ email: email.trim(), password }, create), create ? "Account created." : "Signed in.");
    if (r) setPassword("");
  };
  return (
    <div className="panel settings-card">
      <h3>Account</h3>
      {!configured && <p className="small muted" style={{ marginBottom: "var(--space-3)" }}>Save the project URL and key above first.</p>}
      <form
        className="form-grid"
        onSubmit={(e) => {
          e.preventDefault();
          if (ready) void go(false);
        }}
      >
        <Field label="Email">{(id) => <TextInput id={id} type="email" autoComplete="username" value={email} onChange={(e) => setEmail(e.target.value)} />}</Field>
        <Field label="Password">{(id) => <TextInput id={id} type="password" autoComplete="current-password" value={password} onChange={(e) => setPassword(e.target.value)} />}</Field>
        <div className="row span-2">
          <Button type="submit" variant="primary" disabled={!ready || busy}>
            Sign in
          </Button>
          <Button disabled={!ready || busy} onClick={() => void go(true)}>
            Create account
          </Button>
        </div>
      </form>
    </div>
  );
}

function StatusCard({ status }: { status: SyncStatus }) {
  const { run, busy } = useAction();
  const [confirm, setConfirm] = useState(false);
  const problem = status.state === "error" || status.failedOps > 0 || status.openConflicts > 0;
  return (
    <div className="panel settings-card">
      <div className="spread" style={{ marginBottom: "var(--space-3)" }}>
        <h3 style={{ margin: 0 }}>Status</h3>
        <Badge tone={problem ? "warn" : status.state === "idle" ? "success" : "neutral"}>{STATE_LABEL[status.state] ?? status.state}</Badge>
      </div>
      <dl className="kv">
        <dt>Signed in as</dt>
        <dd>{status.signedIn ? (status.email ?? "Unknown") : "Not signed in"}</dd>
        <dt>Last sync</dt>
        <dd>{lastSync(status.lastSyncAt)}</dd>
        <dt>Waiting to sync</dt>
        <dd className="num">{status.pendingOps}</dd>
        <dt>Failed</dt>
        <dd className="num">{status.failedOps}</dd>
        <dt>Open conflicts</dt>
        <dd className="num">{status.openConflicts}</dd>
        {status.lastError && (
          <>
            <dt>Last error</dt>
            <dd className="error-text selectable">{status.lastError}</dd>
          </>
        )}
      </dl>
      {status.signedIn && (
        <div className="settings-actions">
          <Button icon="refresh" variant="primary" disabled={busy || status.state === "syncing"} onClick={() => void run(() => api.syncNow(), "Sync finished.")}>
            Sync now
          </Button>
          <Button disabled={busy} onClick={() => setConfirm(true)}>
            Sign out
          </Button>
        </div>
      )}
      {confirm && (
        <Confirm
          title="Sign out of sync?"
          body="Your data stays on this device. Changes stop syncing until you sign in again."
          confirmLabel="Sign out"
          onConfirm={() => run(() => api.syncSignOut(), "Signed out.")}
          onClose={() => setConfirm(false)}
        />
      )}
    </div>
  );
}

export function SyncSection({ pd, prefs }: { pd: PrefsDraft; prefs: Preferences }) {
  const { status, error, reload } = useSyncStatus();
  return (
    <SectionShell title="Sync (Supabase)" description="Optional. Keep the same data on more than one computer. Momentum works offline either way.">
      <Connection key={`${prefs.sync.url}|${prefs.sync.publishableKey}`} pd={pd} prefs={prefs} />
      {error && !status ? <ErrorState error={error} onRetry={reload} /> : status && <StatusCard status={status} />}
      {status && !status.signedIn && <SignIn configured={status.configured} />}
      <ConflictList />
    </SectionShell>
  );
}
