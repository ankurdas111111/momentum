import { Button } from "../../components/Button";
import { Badge, ErrorState } from "../../components/Display";
import { Check, Field, TextInput } from "../../components/Form";
import { api } from "../../lib/api";
import { toast, useAction, useQuery } from "../../lib/store";
import type { Preferences, ReminderPrefs } from "../../lib/types";
import { NumberInput } from "./NumberInput";
import { SaveBar, SectionShell } from "./SectionShell";
import type { PrefsDraft } from "./usePrefsDraft";

const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

function snoozeText(until: string | null): string | null {
  if (!until) return null;
  const d = new Date(until);
  if (Number.isNaN(d.getTime())) return until;
  return d.getTime() > Date.now() ? d.toLocaleString(undefined, { weekday: "short", hour: "numeric", minute: "2-digit" }) : null;
}

function TimeField({ label, value, onChange }: { label: string; value: string; onChange: (v: string) => void }) {
  return <Field label={label}>{(id) => <TextInput id={id} type="time" value={value} onChange={(e) => onChange(e.target.value)} />}</Field>;
}

function NotificationTools() {
  const { data: info, error, reload } = useQuery(() => api.getAppInfo());
  const { run, busy } = useAction();
  if (error && !info) return <ErrorState error={error} onRetry={reload} />;
  const until = snoozeText(info?.snoozedUntil ?? null);
  const perm = info?.notificationPermission ?? "unknown";
  return (
    <div className="panel settings-card">
      <h3>Notifications</h3>
      <div className="row-wrap">
        <span className="small muted">System permission</span>
        <Badge tone={perm === "granted" ? "success" : "warn"}>{perm === "granted" ? "Allowed" : perm === "denied" ? "Blocked in system settings" : perm === "prompt" ? "Not asked yet" : perm}</Badge>
      </div>
      <div className="settings-actions" style={{ marginTop: "var(--space-3)" }}>
        <Button
          icon="bell"
          disabled={busy}
          onClick={async () => {
            const msg = await run(() => api.sendTestNotification());
            if (msg) toast("Test sent. If no notification appeared, see the note below.");
          }}
        >
          Send test notification
        </Button>
        {until ? (
          <>
            <span className="small">Snoozed until {until}</span>
            <Button disabled={busy} onClick={() => run(() => api.snoozeReminders(0), "Reminders resumed.")}>
              Resume
            </Button>
          </>
        ) : (
          <Button icon="clock" disabled={busy} onClick={() => run(() => api.snoozeReminders(60), "Reminders snoozed for 1 hour.")}>
            Snooze 1 hour
          </Button>
        )}
      </div>
      <p className="xs muted" style={{ marginTop: "var(--space-3)", maxWidth: 620 }}>
        Reminders also appear inside Momentum while it's open. If system notifications don't show up, allow them in{" "}
        {info?.platform === "windows" ? (
          "Settings > System > Notifications, and check that Focus assist is off."
        ) : (
          <>
            System Settings &gt; Notifications for <strong>{import.meta.env.DEV ? "Terminal" : "Momentum"}</strong>
            {import.meta.env.DEV && " (development builds send notifications as Terminal)"}, and check that a Focus mode isn't hiding them.
          </>
        )}
      </p>
    </div>
  );
}

export function RemindersSection({ pd, prefs }: { pd: PrefsDraft; prefs: Preferences }) {
  const r = prefs.reminders;
  const set = (patch: Partial<ReminderPrefs>) => pd.edit((p) => ({ ...p, reminders: { ...p.reminders, ...patch } }));
  const toggleDay = (n: number) => set({ workdays: r.workdays.includes(n) ? r.workdays.filter((d) => d !== n) : [...r.workdays, n].sort((a, b) => a - b) });
  const invalid =
    r.workdayIntervalMinutes < 30 || r.workdayIntervalMinutes > 480 ? "Reminder interval must be 30 to 480 minutes." : undefined;

  return (
    <SectionShell title="Reminders" description="Gentle nudges at the times you choose. Never more often than the interval below.">
      <p className="warn-note" style={{ marginBottom: "var(--space-4)" }}>
        Reminders run while Momentum is open or in the menu bar (macOS) / system tray (Windows). After Quit nothing runs. Turn on Launch at login to keep reminders across restarts.
      </p>
      <div className="panel settings-card">
        <Check label="Enable reminders" checked={r.enabled} onChange={(v) => set({ enabled: v })} />
        <fieldset disabled={!r.enabled} style={{ marginTop: "var(--space-4)" }}>
          <div className="stack" style={{ gap: "var(--space-5)" }}>
            <div>
              <div className="field-label" id="rem-days" style={{ marginBottom: 6 }}>
                Workdays
              </div>
              <div className="day-toggles" role="group" aria-labelledby="rem-days">
                {DAYS.map((name, i) => (
                  <button key={name} type="button" className="day-toggle" aria-pressed={r.workdays.includes(i + 1)} onClick={() => toggleDay(i + 1)}>
                    {name}
                  </button>
                ))}
              </div>
            </div>
            <div className="form-grid-3">
              <TimeField label="Workday starts" value={r.workdayStart} onChange={(v) => set({ workdayStart: v })} />
              <TimeField label="Workday ends" value={r.workdayEnd} onChange={(v) => set({ workdayEnd: v })} />
              <Field label="Remind every (minutes)">{(id) => <NumberInput id={id} min={30} max={480} step={5} value={r.workdayIntervalMinutes} onChange={(n) => set({ workdayIntervalMinutes: n })} />}</Field>
              <TimeField label="Night session starts" value={r.nightStart} onChange={(v) => set({ nightStart: v })} />
              <TimeField label="Night session ends" value={r.nightEnd} onChange={(v) => set({ nightEnd: v })} />
              <span />
              <TimeField label="Quiet hours start" value={r.quietStart} onChange={(v) => set({ quietStart: v })} />
              <TimeField label="Quiet hours end" value={r.quietEnd} onChange={(v) => set({ quietEnd: v })} />
            </div>
            <div className="stack-sm">
              <Check label="Near-end alert" hint="A heads-up shortly before the day ends if the minimum is not met yet." checked={r.nearEndAlert} onChange={(v) => set({ nearEndAlert: v })} />
              <Check label="Minimum-met alert" hint="A short note when you reach today's minimum." checked={r.minimumAlert} onChange={(v) => set({ minimumAlert: v })} />
            </div>
          </div>
        </fieldset>
      </div>
      <NotificationTools />
      <SaveBar dirty={pd.dirty} busy={pd.busy} blocked={invalid} onSave={() => void pd.save()} onDiscard={pd.discard} />
    </SectionShell>
  );
}
