import { useEffect, useState } from "react";
import { Button } from "../../components/Button";
import { Field, Select, TextArea, TextInput } from "../../components/Form";
import { api } from "../../lib/api";
import { useAction } from "../../lib/store";
import type { Difficulty, DsaProblem, ProblemPatch } from "../../lib/types";
import { PatternPicker } from "./PatternPicker";
import { DIFFICULTIES, isDifficulty } from "./shared";

const TEXT_KEYS = ["title", "url", "platform", "pattern", "keyInsight", "notes"] as const;
type TextKey = (typeof TEXT_KEYS)[number];
type Draft = Partial<Record<TextKey, string>> & { difficulty?: Difficulty };

/** Only edited fields live in the draft; everything else follows the saved problem, so a key
 *  insight filled in by logging an attempt is never overwritten by stale form state. */
function buildPatch(p: DsaProblem, d: Draft): ProblemPatch {
  const patch: ProblemPatch = {};
  for (const k of TEXT_KEYS) {
    const v = d[k]?.trim();
    if (v !== undefined && v !== p[k]) patch[k] = v;
  }
  if (d.difficulty && d.difficulty !== p.difficulty) patch.difficulty = d.difficulty;
  return patch;
}

export function DetailsForm({ problem, patterns, onSaved, onDirty }: { problem: DsaProblem; patterns: string[]; onSaved: (p: DsaProblem) => void; onDirty?: (dirty: boolean) => void }) {
  const { run, busy } = useAction();
  const [draft, setDraft] = useState<Draft>({});
  const val = (k: TextKey): string => draft[k] ?? problem[k];
  const set = (k: TextKey) => (v: string) => setDraft((d) => ({ ...d, [k]: v }));
  const patch = buildPatch(problem, draft);
  const dirty = Object.keys(patch).length > 0;
  useEffect(() => onDirty?.(dirty), [dirty, onDirty]);
  const valid = val("title").trim() !== "" && val("pattern").trim() !== "";

  const save = async () => {
    const updated = await run(() => api.updateProblem(problem.id, patch), "Details saved.");
    if (updated) {
      setDraft({});
      onSaved(updated);
    }
  };

  return (
    <form
      className="form-grid"
      onSubmit={(e) => {
        e.preventDefault();
        if (dirty && valid && !busy) void save();
      }}
    >
      <Field label="Title" className="span-2">
        {(id) => <TextInput id={id} value={val("title")} onChange={(e) => set("title")(e.target.value)} />}
      </Field>
      <Field label="URL" hint="Plain text for copying. Not opened from here." className="span-2">
        {(id) => <TextInput id={id} value={val("url")} onChange={(e) => set("url")(e.target.value)} placeholder="https://" />}
      </Field>
      <Field label="Platform">{(id) => <TextInput id={id} value={val("platform")} onChange={(e) => set("platform")(e.target.value)} placeholder="LeetCode" />}</Field>
      <Field label="Difficulty">
        {(id) => (
          <Select
            id={id}
            value={draft.difficulty ?? problem.difficulty}
            options={DIFFICULTIES}
            onChange={(e) => {
              const v = e.target.value;
              if (isDifficulty(v)) setDraft((d) => ({ ...d, difficulty: v }));
            }}
          />
        )}
      </Field>
      <PatternPicker value={val("pattern")} patterns={patterns} onChange={set("pattern")} />
      <Field label="Key insight" className="span-2">
        {(id) => <TextArea id={id} rows={2} value={val("keyInsight")} onChange={(e) => set("keyInsight")(e.target.value)} />}
      </Field>
      <Field label="Notes" className="span-2">
        {(id) => <TextArea id={id} rows={3} value={val("notes")} onChange={(e) => set("notes")(e.target.value)} />}
      </Field>
      <div className="span-2 row" style={{ justifyContent: "flex-end" }}>
        <Button type="submit" disabled={!dirty || !valid || busy}>
          Save details
        </Button>
      </div>
    </form>
  );
}
