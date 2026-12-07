import { useId, type InputHTMLAttributes, type ReactNode, type SelectHTMLAttributes, type TextareaHTMLAttributes } from "react";

export function Field({ label, hint, children, className = "" }: { label: string; hint?: ReactNode; children: (id: string) => ReactNode; className?: string }) {
  const id = useId();
  return (
    <div className={`field ${className}`}>
      <label className="field-label" htmlFor={id}>
        {label}
      </label>
      {children(id)}
      {hint && <span className="field-hint">{hint}</span>}
    </div>
  );
}

export function TextInput(props: InputHTMLAttributes<HTMLInputElement>) {
  return <input className="input" {...props} />;
}

export function TextArea({ code, ...props }: TextareaHTMLAttributes<HTMLTextAreaElement> & { code?: boolean }) {
  return <textarea className={`textarea ${code ? "code" : ""}`} {...props} />;
}

export function Select({ options, ...props }: SelectHTMLAttributes<HTMLSelectElement> & { options: { value: string; label: string }[] }) {
  return (
    <select className="select" {...props}>
      {options.map((o) => (
        <option key={o.value} value={o.value}>
          {o.label}
        </option>
      ))}
    </select>
  );
}

export function Check({
  label,
  checked,
  onChange,
  hint,
  disabled,
}: {
  label: ReactNode;
  checked: boolean;
  onChange: (v: boolean) => void;
  hint?: ReactNode;
  disabled?: boolean;
}) {
  return (
    <label className="check" style={disabled ? { opacity: 0.55 } : undefined}>
      <input type="checkbox" checked={checked} disabled={disabled} onChange={(e) => onChange(e.target.checked)} />
      <span>
        {label}
        {hint && <span className="field-hint" style={{ display: "block" }}>{hint}</span>}
      </span>
    </label>
  );
}

/** 1-5 rating as a radio group (arrow keys move between values). */
export function Rating({ value, onChange, label, max = 5 }: { value: number | null | undefined; onChange: (v: number) => void; label: string; max?: number }) {
  return (
    <div
      className="rating"
      role="radiogroup"
      aria-label={label}
      onKeyDown={(e) => {
        const v = value ?? 0;
        if (e.key === "ArrowRight" || e.key === "ArrowUp") onChange(Math.min(max, v + 1));
        if (e.key === "ArrowLeft" || e.key === "ArrowDown") onChange(Math.max(1, v - 1));
      }}
    >
      {Array.from({ length: max }, (_, i) => i + 1).map((n) => (
        <button key={n} type="button" role="radio" aria-checked={value === n} tabIndex={value === n || (!value && n === 1) ? 0 : -1} onClick={() => onChange(n)}>
          {n}
        </button>
      ))}
    </div>
  );
}

/** Native radio group drawn as cards: each option has a label and an optional one-line hint. */
export function ChoiceCards<T extends string>({
  name,
  legend,
  value,
  options,
  onChange,
}: {
  name: string;
  legend: string;
  value: T;
  options: { value: T; label: string; hint?: string }[];
  onChange: (v: T) => void;
}) {
  return (
    <fieldset className="choice-cards">
      <legend className="field-label">{legend}</legend>
      {options.map((o) => (
        <label key={o.value} className={`choice-card ${value === o.value ? "is-selected" : ""}`}>
          <input type="radio" name={name} value={o.value} checked={value === o.value} onChange={() => onChange(o.value)} />
          <span>
            <span className="choice-card-label">{o.label}</span>
            {o.hint && <span className="field-hint">{o.hint}</span>}
          </span>
        </label>
      ))}
    </fieldset>
  );
}
