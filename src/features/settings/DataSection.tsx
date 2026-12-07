import { useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { Button } from "../../components/Button";
import { Confirm } from "../../components/Dialog";
import { api } from "../../lib/api";
import { dayString } from "../../lib/format";
import { toast, useAction } from "../../lib/store";
import { SectionShell } from "./SectionShell";

const JSON_FILTER = [{ name: "JSON", extensions: ["json"] }];

export function DataSection() {
  const { run, busy } = useAction();
  const [restorePath, setRestorePath] = useState<string | null>(null);
  const today = dayString(new Date());

  const exportBackup = async () => {
    const path = await save({ defaultPath: `momentum-backup-${today}.json`, filters: JSON_FILTER });
    if (!path) return;
    const r = await run(() => api.exportBackup(path));
    if (r) toast(`Backed up ${r.rows} rows to ${r.path}`);
  };

  const snapshot = async () => {
    const path = await save({ defaultPath: `momentum-${today}.sqlite3`, filters: [{ name: "SQLite database", extensions: ["sqlite3"] }] });
    if (!path) return;
    const r = await run(() => api.snapshotDatabase(path));
    if (r) toast(`Saved a snapshot to ${r.path}`);
  };

  const pickRestore = async () => {
    const picked = await open({ multiple: false, directory: false, filters: JSON_FILTER });
    if (typeof picked === "string") setRestorePath(picked);
  };

  return (
    <SectionShell title="Data" description="Everything lives in a local database on this computer. Back it up whenever you like.">
      <div className="panel settings-card">
        <h3>Back up</h3>
        <p className="small muted" style={{ marginBottom: "var(--space-3)" }}>
          A JSON backup is portable and can be restored on any computer. A database snapshot is an exact copy of the file Momentum uses.
        </p>
        <div className="row-wrap">
          <Button icon="arrowRight" disabled={busy} onClick={() => void exportBackup()}>
            Export backup (JSON)
          </Button>
          <Button disabled={busy} onClick={() => void snapshot()}>
            Save database snapshot
          </Button>
        </div>
      </div>

      <div className="panel settings-card">
        <h3>Restore</h3>
        <p className="small muted" style={{ marginBottom: "var(--space-3)" }}>
          Replaces the data on this device with a backup file. A safety snapshot of your current data is saved first.
        </p>
        <Button variant="danger" disabled={busy} onClick={() => void pickRestore()}>
          Restore from backup…
        </Button>
      </div>

      {restorePath && (
        <Confirm
          title="Replace local data with this backup?"
          danger
          confirmLabel="Replace my data"
          body={
            <>
              <p className="selectable" style={{ overflowWrap: "anywhere" }}>
                {restorePath}
              </p>
              <p style={{ marginTop: 8 }}>
                This replaces everything stored on this device. A safety snapshot of the current data is saved first. If cloud sync is on, you will be signed out of it.
              </p>
            </>
          }
          onConfirm={async () => {
            const rows = await run(() => api.importBackup(restorePath));
            if (rows !== undefined) toast(`Restored ${rows} rows.`);
          }}
          onClose={() => setRestorePath(null)}
        />
      )}
    </SectionShell>
  );
}
