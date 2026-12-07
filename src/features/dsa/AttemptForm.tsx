import { useEffect, useState } from "react";
import { Button } from "../../components/Button";
import { Check, Field, Rating, TextArea, TextInput } from "../../components/Form";
import { api } from "../../lib/api";
import { toast, useAction } from "../../lib/store";
import type { DsaProblem } from "../../lib/types";

function inRange(text: string, min: number, max: number): boolean {
  const n = Number(text);
  return text.trim() !== "" && Number.isInteger(n) && n >= min && n <= max;
}

export function AttemptForm({ problemId, today, onLogged, onDirty }: { problemId: string; today: string; onLogged: (p: DsaProblem) => void; onDirty?: (dirty: boolean) => void }) {
  const { run, busy } = useAction();
  const [date, setDate] = useState(today);
  const [mins, setMins] = useState("30");
  const [solved, setSolved] = useState(false);
  const [hints, setHints] = useState("0");
  const [viewed, setViewed] = useState(false);
  const [explainedRaw, setExplained] = useState(false);
  const [confidence, setConfidence] = useState<number | null>(null);
  const [mistakes, setMistakes] = useState("");
  const [insight, setInsight] = useState("");
  // Date and minutes are kept after logging on purpose, so only the attempt's content counts as unsaved.
  const dirty = solved || hints !== "0" || viewed || explainedRaw || confidence !== null || mistakes.trim() !== "" || insight.trim() !== "";
  useEffect(() => onDirty?.(dirty), [dirty, onDirty]);

  const hintCount = Number(hints);
  const canExplain = solved && hintCount === 0 && !viewed;
  const explained = explainedRaw && canExplain;
  const valid = date !== "" && date <= today && inRange(mins, 0, 600) && inRange(hints, 0, 20) && confidence !== null;

  const submit = async () => {
    if (confidence === null) return;
    const updated = await run(() =>
      api.logAttempt({ problemId, attemptedOn: date, minutes: Number(mins), solved, hintsUsed: hintCount, solutionViewed: viewed, explained, confidence, mistakes, insight }),
    );
    if (!updated) return;
    toast(`Logged. Mastery: ${updated.masteryLabel}`);
    onLogged(updated);
    setSolved(false);
    setHints("0");
    setViewed(false);
    setExplained(false);
    setConfidence(null);
    setMistakes("");
    setInsight("");
  };

  return (
    <form
      className="form-grid"
      onSubmit={(e) => {
        e.preventDefault();
        if (valid && !busy) void submit();
      }}
    >
      <Field label="Date">{(id) => <TextInput id={id} type="date" value={date} max={today} onChange={(e) => setDate(e.target.value)} />}</Field>
      <Field label="Minutes spent">
        {(id) => <TextInput id={id} type="number" inputMode="numeric" min={0} max={600} step={5} value={mins} onChange={(e) => setMins(e.target.value)} />}
      </Field>
      <Field label="Hints used" hint="0 to 20">
        {(id) => <TextInput id={id} type="number" inputMode="numeric" min={0} max={20} value={hints} onChange={(e) => setHints(e.target.value)} />}
      </Field>
      <div className="field">
        <span className="field-label">Confidence (required)</span>
        <Rating label="Confidence from 1 to 5" value={confidence} onChange={setConfidence} />
        <span className="field-hint">How sure you are you could solve it again.</span>
      </div>
      <div className="dsa-checks span-2">
        <Check label="Solved it" checked={solved} onChange={setSolved} />
        <Check label="Looked at the solution" checked={viewed} onChange={setViewed} />
        {canExplain ? (
          <Check label="Explained it independently" checked={explained} onChange={setExplained} hint="Counts when you could teach the approach without notes." />
        ) : (
          <label className="check">
            <input type="checkbox" disabled checked={false} readOnly />
            <span>
              Explained it independently
              <span className="field-hint" style={{ display: "block" }}>
                Only available when solved with no hints and no solution viewed.
              </span>
            </span>
          </label>
        )}
      </div>
      <Field label="Mistakes" className="span-2">
        {(id) => <TextArea id={id} rows={2} value={mistakes} onChange={(e) => setMistakes(e.target.value)} placeholder="What went wrong or took too long?" />}
      </Field>
      <Field label="Key insight" className="span-2">
        {(id) => <TextArea id={id} rows={2} value={insight} onChange={(e) => setInsight(e.target.value)} placeholder="The one idea to remember" />}
      </Field>
      <div className="span-2 row" style={{ justifyContent: "flex-end" }}>
        {confidence === null && <span className="xs faint">Rate your confidence to log.</span>}
        <Button type="submit" variant="primary" disabled={!valid || busy}>
          Log attempt
        </Button>
      </div>
    </form>
  );
}
