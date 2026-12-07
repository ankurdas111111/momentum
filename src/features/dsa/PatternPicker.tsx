import { useState } from "react";
import { Field, Select, TextInput } from "../../components/Form";
import { OTHER } from "./shared";

/** Select of known patterns plus "Other…", which reveals a text input for a custom one.
 *  Renders two grid cells (the select and, when needed, the custom name). */
export function PatternPicker({ value, patterns, onChange }: { value: string; patterns: string[]; onChange: (pattern: string) => void }) {
  const [other, setOther] = useState(false);
  const options = [...patterns.map((p) => ({ value: p, label: p })), { value: OTHER, label: "Other…" }];
  return (
    <>
      <Field label="Pattern">
        {(id) => (
          <Select
            id={id}
            value={other ? OTHER : value}
            options={options}
            onChange={(e) => {
              if (e.target.value === OTHER) {
                setOther(true);
                onChange("");
              } else {
                setOther(false);
                onChange(e.target.value);
              }
            }}
          />
        )}
      </Field>
      {other && (
        <Field label="Other pattern" hint="Required. It becomes a new pattern tile.">
          {(id) => <TextInput id={id} autoFocus value={value} maxLength={60} placeholder="e.g. Bit manipulation" onChange={(e) => onChange(e.target.value)} />}
        </Field>
      )}
    </>
  );
}
