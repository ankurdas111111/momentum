import { Button } from "../../components/Button";
import { Select, TextInput } from "../../components/Form";
import type { ItemLink } from "../../lib/types";
import { LINK_KINDS } from "./levels";

/** Label + URL + kind rows. Empty rows are dropped when saving. */
export function LinksEditor({ links, onChange }: { links: ItemLink[]; onChange: (next: ItemLink[]) => void }) {
  const set = (i: number, patch: Partial<ItemLink>) => onChange(links.map((l, n) => (n === i ? { ...l, ...patch } : l)));
  return (
    <div className="d-sec">
      <div className="d-sec-title">Links</div>
      <div className="stack-sm">
        {links.length === 0 && <span className="small muted">No links yet. Add the repo, a test or the note that proves it.</span>}
        {links.map((l, i) => (
          <div key={i} className="link-row">
            <TextInput aria-label={`Link ${i + 1} label`} placeholder="Label" value={l.label} onChange={(e) => set(i, { label: e.target.value })} />
            <TextInput aria-label={`Link ${i + 1} URL`} placeholder="https://…" value={l.url} onChange={(e) => set(i, { url: e.target.value })} />
            <Select aria-label={`Link ${i + 1} kind`} value={l.kind} options={LINK_KINDS} onChange={(e) => set(i, { kind: e.target.value })} />
            <Button variant="ghost" icon="x" aria-label={`Remove link ${i + 1}`} onClick={() => onChange(links.filter((_, n) => n !== i))} />
          </div>
        ))}
        <div>
          <Button variant="ghost" size="sm" icon="plus" onClick={() => onChange([...links, { label: "", url: "", kind: "note" }])}>
            Add link
          </Button>
        </div>
      </div>
    </div>
  );
}
