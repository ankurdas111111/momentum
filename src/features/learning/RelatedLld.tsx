import { Field, Select } from "../../components/Form";
import { api } from "../../lib/api";
import { useQuery } from "../../lib/store";

/** Java concepts can point at the LLD exercise that practises them. */
export function RelatedLld({ value, onChange }: { value: string; onChange: (id: string) => void }) {
  const { data } = useQuery(() => api.listItems(["lld"]));
  const options = [{ value: "", label: "None" }, ...(data ?? []).map((i) => ({ value: i.id, label: i.title }))];
  return (
    <div className="d-sec">
      <Field label="Related LLD exercise" hint="The exercise where you practise this concept.">
        {(id) => <Select id={id} value={value} options={options} onChange={(e) => onChange(e.target.value)} />}
      </Field>
    </div>
  );
}
