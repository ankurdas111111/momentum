import { useRef, useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { Button } from "../../components/Button";
import { Confirm } from "../../components/Dialog";
import { api } from "../../lib/api";
import { useAction, useQuery } from "../../lib/store";
import type { PlanImport, PlanTrackSummary } from "../../lib/types";

export const TRACK_LABEL: Record<string, string> = {
  java: "Java",
  dsa: "DSA",
  lld: "LLD",
  spring: "Spring Boot",
  backend: "Backend",
  capstone: "Capstone",
  interview: "Interview prep",
  other: "Other",
};
const MAX_BYTES = 1_000_000;

function TrackLine({ t, action }: { t: PlanTrackSummary; action?: React.ReactNode }) {
  return (
    <li className="plan-track">
      <span className="plan-track-name">{TRACK_LABEL[t.track] ?? t.track}</span>
      <span className="grow small">
        <span className="num">
          {t.done} of {t.total} done
        </span>
        <span className="muted"> · {t.current ? `now: ${t.current}` : "finished"}</span>
      </span>
      {action}
    </li>
  );
}

/** Upload the user's own plan as CSV at any time; each track then runs one step after another. */
export function PlanUpload() {
  const plan = useQuery(() => api.getMyPlan());
  const { run, busy } = useAction();
  const input = useRef<HTMLInputElement>(null);
  // The last import, shown under the button so it's clear the plan was saved.
  const [file, setFile] = useState<{ name: string; preview: PlanImport } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [removing, setRemoving] = useState<string | null>(null);

  const choose = async (f: File | undefined) => {
    if (!f) return;
    setError(null);
    setFile(null);
    if (f.size > MAX_BYTES) return setError("That file is over 1 MB. A plan CSV is usually a few KB; check it's the right file.");
    const text = await f.text();
    // Check first so a bad file shows its line errors here and nothing is saved.
    try {
      await api.previewPlanCsv(text);
    } catch (e) {
      return setError(e instanceof Error ? e.message : String(e));
    }
    // One step: choosing the file imports it (an easy-to-miss second button lost uploads, 2026-12-07).
    const r = await run(() => api.importPlanCsv(text), "Plan imported. Today now follows it.");
    if (r) setFile({ name: f.name, preview: r });
  };

  const saveSample = async () => {
    const path = await save({ defaultPath: "momentum-plan-sample.csv", filters: [{ name: "CSV", extensions: ["csv"] }] });
    if (path) await run(() => api.savePlanSample(path), "Sample saved. Open it in Excel, Numbers or Google Sheets.");
  };

  const tracks = plan.data?.tracks ?? [];
  return (
    <section className="setup-section" aria-labelledby="setup-plan">
      <h3 id="setup-plan">Your study plan (CSV)</h3>
      <p className="muted small">
        Upload your plan whenever it changes; choosing the file imports it straight away. Each track's steps show on Today one after another: a step stays until you mark it done, then the next one
        appears. A new upload replaces the tracks it contains and keeps the progress of steps whose title didn't change. Tracks you don't upload keep
        Momentum's built-in topics.
      </p>
      <div className="row-wrap">
        <Button variant="primary" icon="arrowRight" disabled={busy} onClick={() => input.current?.click()}>
          Upload plan CSV…
        </Button>
        <Button disabled={busy} onClick={() => void saveSample()}>
          Save sample CSV…
        </Button>
        <input
          ref={input}
          type="file"
          accept=".csv,text/csv"
          hidden
          onChange={(e) => {
            void choose(e.target.files?.[0]);
            e.target.value = "";
          }}
        />
      </div>
      <p className="xs muted" style={{ marginTop: 8 }}>
        Columns: <code>track</code> (java, dsa, lld, spring, backend, capstone, interview, other), <code>step</code> (1, 2, 3…), <code>title</code>, and
        optionally <code>total_minutes</code>, <code>notes</code> and <code>status</code> (todo, doing or done, to say where you are now).
      </p>

      {error && (
        <div className="plan-error small" role="alert">
          {error}
        </div>
      )}

      {file && (
        <div className="panel plan-preview" role="status">
          <div className="small" style={{ fontWeight: 600 }}>
            Imported {file.name}: {file.preview.rows} steps in {file.preview.tracks.length} {file.preview.tracks.length === 1 ? "track" : "tracks"}. Today
            now follows it.
          </div>
          {file.preview.untouchedTracks.length > 0 && (
            <p className="xs muted">Kept as they are: {file.preview.untouchedTracks.map((t) => TRACK_LABEL[t] ?? t).join(", ")}.</p>
          )}
        </div>
      )}

      {tracks.length > 0 && (
        <>
          <div className="topic-group-title xs" style={{ marginTop: 14 }}>
            Current plan
          </div>
          <ul className="plan-tracks">
            {tracks.map((t) => (
              <TrackLine
                key={t.track}
                t={t}
                action={
                  <Button size="sm" variant="ghost" disabled={busy} onClick={() => setRemoving(t.track)}>
                    Remove
                  </Button>
                }
              />
            ))}
          </ul>
        </>
      )}

      {removing && (
        <Confirm
          title={`Remove your ${TRACK_LABEL[removing] ?? removing} plan?`}
          body="Its steps are removed from this Mac and the track goes back to Momentum's built-in topics. Completed tasks stay in your history."
          confirmLabel="Remove plan"
          danger
          onConfirm={() => run(() => api.clearPlanTrack(removing), "Plan removed.")}
          onClose={() => setRemoving(null)}
        />
      )}
    </section>
  );
}
