import { Field, Select, TextInput } from "../../components/Form";
import { MODE_LABEL } from "../../lib/format";
import type { Preferences, StudyMode } from "../../lib/types";
import { NumberInput } from "./NumberInput";
import { SaveBar, SectionShell } from "./SectionShell";
import type { PrefsDraft } from "./usePrefsDraft";

const MODE_OPTIONS = (Object.keys(MODE_LABEL) as StudyMode[]).map((m) => ({ value: m, label: MODE_LABEL[m] }));

export function ProfileSection({ pd, prefs }: { pd: PrefsDraft; prefs: Preferences }) {
  const { profile, capacity } = prefs;
  const setProfile = (patch: Partial<Preferences["profile"]>) => pd.edit((p) => ({ ...p, profile: { ...p.profile, ...patch } }));
  const setCapacity = (patch: Partial<Preferences["capacity"]>) => pd.edit((p) => ({ ...p, capacity: { ...p.capacity, ...patch } }));
  const invalid =
    capacity.minimum < 0 || capacity.reduced < capacity.minimum
      ? "A Low day must be at least the minimum."
      : capacity.normal < capacity.reduced
        ? "A Normal day must be at least a Low day."
      : profile.experienceYears < 0
        ? "Experience cannot be negative."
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
          <Field label="Low day (minutes)" hint="All of it goes to your night blocks; no workday task.">
            {(id) => <NumberInput id={id} min={10} max={600} step={5} value={capacity.reduced} onChange={(n) => setCapacity({ reduced: n })} />}
          </Field>
          <Field label="Normal day (minutes)" hint="Your schedule, scaled to this. High adds 30 minutes.">
            {(id) => <NumberInput id={id} min={10} max={720} step={5} value={capacity.normal} onChange={(n) => setCapacity({ normal: n })} />}
          </Field>
          <Field label="Streak minimum (minutes)" hint="Studying this much keeps your streak, whatever the day size.">
            {(id) => <NumberInput id={id} min={5} max={240} step={5} value={capacity.minimum} onChange={(n) => setCapacity({ minimum: n })} />}
          </Field>
          <Field label="Default day" hint="How each new day starts. You can change it any time during the day.">
            {(id) => <Select id={id} value={prefs.defaultMode} options={MODE_OPTIONS} onChange={(e) => pd.edit((p) => ({ ...p, defaultMode: e.target.value as StudyMode }))} />}
          </Field>
        </div>
      </div>

      <SaveBar dirty={pd.dirty} busy={pd.busy} blocked={invalid} onSave={() => void pd.save()} onDiscard={pd.discard} />
    </SectionShell>
  );
}
