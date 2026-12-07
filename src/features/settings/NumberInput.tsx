import { useEffect, useState } from "react";
import { TextInput } from "../../components/Form";

/** Number field that lets you clear and retype; only commits finite values, restores on blur. */
export function NumberInput({
  id,
  value,
  onChange,
  min,
  max,
  step,
  "aria-label": ariaLabel,
}: {
  id?: string;
  value: number;
  onChange: (n: number) => void;
  min?: number;
  max?: number;
  step?: number;
  "aria-label"?: string;
}) {
  const [text, setText] = useState(String(value));
  useEffect(() => {
    setText((t) => (t.trim() !== "" && Number(t) === value ? t : String(value)));
  }, [value]);
  return (
    <TextInput
      id={id}
      type="number"
      inputMode="numeric"
      aria-label={ariaLabel}
      min={min}
      max={max}
      step={step}
      value={text}
      onChange={(e) => {
        setText(e.target.value);
        const n = e.target.valueAsNumber;
        // Commit only what the backend accepts: whole numbers when the step is whole, inside min..max.
        // Anything else stays as typed text and snaps back on blur (review 2026-12-08: "45.5" or "700"
        // used to reach Save and fail with a cryptic deserialisation error).
        const whole = step === undefined || Number.isInteger(step);
        if (!Number.isFinite(n) || (whole && !Number.isInteger(n))) return;
        if ((min !== undefined && n < min) || (max !== undefined && n > max)) return;
        onChange(n);
      }}
      onBlur={() => setText(String(value))}
    />
  );
}
