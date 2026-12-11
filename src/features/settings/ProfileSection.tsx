import { Field, Select, TextInput } from "../../components/Form";
import { MODE_LABEL } from "../../lib/format";
import type { Preferences, StudyMode } from "../../lib/types";
import { NumberInput } from "./NumberInput";
import { SaveBar, SectionShell } from "./SectionShell";
import type { PrefsDraft } from "./usePrefsDraft";

// Decision 0001 (2026-12-12): the menu is the default.
const PLAN_STYLES = [
  { value: "menu", label: "Pick what to study (menu)" },
  { value: "schedule", label: "Fixed schedule" },
];
// Owner 2026-12-11: "mostly Sunday I take a day off".
const OFF_DAYS = [
  { value: "", label: "None" },
  ...(["mon", "tue", "wed", "thu", "fri", "sat", "sun"] as const).map((d, i) => ({
    value: d,
    label: ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"][i]!,
  })),
];
const MODE_OPTIONS = (Object.keys(MODE_LABEL) as StudyMode[]).map((m) => ({ value: m, label: MODE_LABEL[m] }));

export function ProfileSection({ pd, prefs }: { pd: PrefsDraft; prefs: Preferences }) {
  const { profile, capacity } = prefs;
  const dayEnd = prefs.dayEnd ?? "05:00";
  const [eh, em] = dayEnd.split(":").map(Number);
  const dayEndOk = /^\d{2}:\d{2}$/.test(dayEnd) && (eh ?? 99) * 60 + (em ?? 0) <= 6 * 60;
  const setProfile = (patch: Partial<Preferences["profile"]>) => pd.edit((p) => ({ ...p, profile: { ...p.profile, ...patch } }));
  const setCapacity = (patch: Partial<Preferences["capacity"]>) => pd.edit((p) => ({ ...p, capacity: { ...p.capacity, ...patch } }));
  const invalid =
    capacity.minimum < 0 || capacity.reduced < capacity.minimum
      ? "A Light day must be at least the minimum."
      : capacity.normal < capacity.reduced
        ? "A Steady day must be at least a Light day."
      : profile.experienceYears < 0
        ? "Experience cannot be negative."
      : !dayEndOk
        ? "Your day can end between 00:00 and 06:00."
        : undefined;

  return (
    <SectionShell title="Profile & capacity" description="Used to shape suggestions and how much a day asks of you. Stays on this device unless you turn on sync.">
      <div className="panel settings-card">
        <h3>About you</h3>
        <div className="form-grid">
          <Field label="Name">{(id) => <TextInput id={id} value={profile.name} onChange={(e) => setProfile({ name: e.target.value })} />}</Field>
          <Field label="Current role">{(id) => <TextInput id={id} value={profile.currentRole} onChange={(e) => setProfile({ currentRole: e.target.value })} />}</Field>
          <Field label="Years of experience">{(id) => <NumberInput id={id} min={0} max={60} step={0.5} value={profile.experienceYears} onChange={(n) => setProfile({ experienceYears: n })} />}</Field>
          <Field label="Target">{(id) => <TextInput id={id} value={profile.target} onChange={(e) => setProfile({ target: e.target.value })} placeholder="e.g. Senior backend engineer" />}</Field>
          <Field label="Backend stack">{(id) => <TextInput id={id} value={profile.backendStack} onChange={(e) => setProfile({ backendStack: e.target.value })} />}</Field>
          <Field label="DSA language">{(id) => <TextInput id={id} value={profile.dsaLanguage} onChange={(e) => setProfile({ dsaLanguage: e.target.value })} />}</Field>
        </div>
      </div>

      <div className="panel settings-card">
        <h3>Daily capacity</h3>
        <div className="form-grid-3">
          <Field label="Light day (minutes)" hint="For tired days. All of it goes to your night blocks; no workday task.">
            {(id) => <NumberInput id={id} min={10} max={600} step={5} value={capacity.reduced} onChange={(n) => setCapacity({ reduced: n })} />}
          </Field>
          <Field label="Steady day (minutes)" hint="Your everyday win; the schedule is scaled to it. A Bonus round adds 1 hour.">
            {(id) => <NumberInput id={id} min={10} max={720} step={5} value={capacity.normal} onChange={(n) => setCapacity({ normal: n })} />}
          </Field>
          <Field label="Streak minimum (minutes)" hint="Studying this much keeps your streak, whatever the day size.">
            {(id) => <NumberInput id={id} min={5} max={240} step={5} value={capacity.minimum} onChange={(n) => setCapacity({ minimum: n })} />}
          </Field>
          <Field label="Default day" hint="How each new day starts. You can change it any time during the day.">
            {(id) => <Select id={id} value={prefs.defaultMode} options={MODE_OPTIONS} onChange={(e) => pd.edit((p) => ({ ...p, defaultMode: e.target.value as StudyMode }))} />}
          </Field>
          <Field label="How Today works" hint="Menu: pick what to study when you sit down; the day has a time goal. Schedule: fixed cards per block.">
            {(id) => <Select id={id} value={prefs.planStyle ?? "menu"} options={PLAN_STYLES} onChange={(e) => pd.edit((p) => ({ ...p, planStyle: e.target.value }))} />}
          </Field>
          <Field label="Weekly day off" hint="Opens as a rest day: nothing is due and your streak holds. You can still study that day.">
            {(id) => <Select id={id} value={prefs.offDay ?? "sun"} options={OFF_DAYS} onChange={(e) => pd.edit((p) => ({ ...p, offDay: e.target.value }))} />}
          </Field>
        </div>
      </div>

      <div className="panel settings-card">
        <h3>When your day ends</h3>
        <p className="small muted day-end-note">
          Your day ends when you rest, not when the clock strikes twelve. A session at 1 AM still belongs to the day you
          started it, so tonight's plan, your minutes and your streak stay together until you've actually called it a
          night. Set this to about when you usually go to sleep.
        </p>
        <div className="form-grid-3">
          <Field label="Day ends at" hint="Between midnight and 6 AM. The next day starts at the same time.">
            {(id) => (
              <TextInput id={id} type="time" min="00:00" max="06:00" step={900} value={dayEnd} onChange={(e) => pd.edit((p) => ({ ...p, dayEnd: e.target.value }))} />
            )}
          </Field>
        </div>
      </div>

      <SaveBar dirty={pd.dirty} busy={pd.busy} blocked={invalid} onSave={() => void pd.save()} onDiscard={pd.discard} />
    </SectionShell>
  );
}
