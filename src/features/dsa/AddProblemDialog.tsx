import { useState } from "react";
import { Button } from "../../components/Button";
import { Dialog } from "../../components/Dialog";
import { Field, Select, TextArea, TextInput } from "../../components/Form";
import { api } from "../../lib/api";
import { useAction } from "../../lib/store";
import type { Difficulty, DsaProblem } from "../../lib/types";
import { PatternPicker } from "./PatternPicker";
import { DIFFICULTIES, isDifficulty } from "./shared";

export function AddProblemDialog({ patterns, onCreated, onClose }: { patterns: string[]; onCreated: (p: DsaProblem) => void; onClose: () => void }) {
  const { run, busy } = useAction();
  const [title, setTitle] = useState("");
  const [url, setUrl] = useState("");
  const [platform, setPlatform] = useState("");
  const [pattern, setPattern] = useState(patterns[0] ?? "");
  const [difficulty, setDifficulty] = useState<Difficulty>("medium");
  const [notes, setNotes] = useState("");
  const valid = title.trim().length > 0 && pattern.trim().length > 0;

  const save = async () => {
    const created = await run(
      () => api.createProblem({ title, url, platform, pattern, difficulty, notes }),
      "Problem added. Log your first attempt when you're ready.",
    );
    if (created) onCreated(created);
  };

  return (
    <Dialog
      title="Add a problem"
      description="Mastery starts at zero and rises only as you log attempts."
      wide
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" disabled={!valid || busy} onClick={save}>
            Add problem
          </Button>
        </>
      }
    >
      <form
        className="form-grid"
        onSubmit={(e) => {
          e.preventDefault();
          if (valid && !busy) void save();
        }}
      >
        <Field label="Title" className="span-2">
          {(id) => <TextInput id={id} data-autofocus value={title} onChange={(e) => setTitle(e.target.value)} placeholder="e.g. Two Sum" />}
        </Field>
        <Field label="URL" hint="Stored as text only; it is never opened from here." className="span-2">
          {(id) => <TextInput id={id} value={url} onChange={(e) => setUrl(e.target.value)} placeholder="https://" />}
        </Field>
        <Field label="Platform">{(id) => <TextInput id={id} value={platform} onChange={(e) => setPlatform(e.target.value)} placeholder="LeetCode" />}</Field>
        <Field label="Difficulty">
          {(id) => (
            <Select
              id={id}
              value={difficulty}
              options={DIFFICULTIES}
              onChange={(e) => {
                if (isDifficulty(e.target.value)) setDifficulty(e.target.value);
              }}
            />
          )}
        </Field>
        <PatternPicker value={pattern} patterns={patterns} onChange={setPattern} />
        <Field label="Notes" className="span-2">
          {(id) => <TextArea id={id} rows={2} value={notes} onChange={(e) => setNotes(e.target.value)} />}
        </Field>
        <button type="submit" hidden />
      </form>
    </Dialog>
  );
}
