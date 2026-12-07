import type { StageInfo } from "../../lib/bindings/StageInfo";
import { levelName } from "./levels";

/** Radio list of a kind's six stages, each with the shared evidence level it maps to. */
export function StagePicker({ stages, value, onChange, needsEvidence }: { stages: StageInfo[]; value: number; onChange: (stage: number) => void; needsEvidence: boolean }) {
  return (
    <fieldset className="stage-list">
      <legend className="d-sec-title">Stage</legend>
      {stages.map((s) => (
        <label key={s.index} className={`stage-opt ${value === s.index ? "on" : ""}`}>
          <input type="radio" name="item-stage" checked={value === s.index} onChange={() => onChange(s.index)} />
          <span className="stage-name">{s.label}</span>
          <span className="xs faint">
            level {s.level}: {levelName(s.level)}
          </span>
        </label>
      ))}
      <span className={`field-hint ${needsEvidence ? "warn-text" : ""}`} role={needsEvidence ? "alert" : undefined}>
        {needsEvidence
          ? "This stage needs evidence. Add what you built or explained, an example, or a link below."
          : "Independent stages need evidence."}
      </span>
    </fieldset>
  );
}
