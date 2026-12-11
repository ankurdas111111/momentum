import { useState } from "react";
import { Button } from "../../components/Button";
import { Confirm } from "../../components/Dialog";
import { Field, Select, TextInput } from "../../components/Form";
import { api } from "../../lib/api";
import { CATEGORY_LABEL } from "../../lib/format";
import { useAction } from "../../lib/store";
import type { ScheduleBlock, Slot } from "../../lib/types";
import { NumberInput } from "./NumberInput";

const CATEGORY_KEYS = ["java", "dsa", "lld", "focus", "alternate", "spring", "backend", "capstone", "interview", "review", "applications"];
const SPECIAL_LABEL: Record<string, string> = {
  focus: "Focus (follows your roadmap phase)",
  alternate: "Java or DSA (alternate days)",
  applications: "Job applications",
};
const CATEGORIES = CATEGORY_KEYS.map((value) => ({
  value,
  label: SPECIAL_LABEL[value] ?? (CATEGORY_LABEL as Record<string, string>)[value] ?? value,
}));

interface Props {
  /** Existing block; omit to draft a new block in `slot`. */
  block?: ScheduleBlock;
  slot?: Slot;
  canUp?: boolean;
  canDown?: boolean;
  busy: boolean;
  onMove?: (dir: -1 | 1) => void;
  onDone?: () => void;
}

/** One editable schedule block. Without `block` it is a draft for a new block in `slot`. */
export function BlockRow(props: Props) {
  const { block, busy, onDone, onMove } = props;
  const { run } = useAction();
  const [title, setTitle] = useState(block?.title ?? "");
  const [category, setCategory] = useState(block?.category ?? "java");
  const [mins, setMins] = useState(block?.minutes ?? 30);
  const [confirming, setConfirming] = useState(false);
  const dirty = !block || title !== block.title || category !== block.category || mins !== block.minutes;
  const valid = title.trim().length > 0 && Number.isInteger(mins) && mins >= 5 && mins <= 240;

  const save = async () => {
    const slot = block?.slot ?? props.slot ?? "any";
    const r = await run(() => api.saveBlock({ id: block?.id ?? null, slot, category, title: title.trim(), minutes: mins }), block ? "Block saved." : "Block added.");
    if (r && !block) onDone?.();
  };

  return (
    <div className="block-row">
      <Field label="Title">{(id) => <TextInput id={id} value={title} onChange={(e) => setTitle(e.target.value)} placeholder="e.g. Java concurrency" />}</Field>
      <Field label="Category">{(id) => <Select id={id} value={category} options={CATEGORIES} onChange={(e) => setCategory(e.target.value)} />}</Field>
      <Field label="Minutes" hint="5 to 240">
        {(id) => <NumberInput id={id} min={5} max={240} step={5} value={mins} onChange={setMins} />}
      </Field>
      <div className="block-actions">
        <Button variant="primary" size="sm" disabled={!dirty || !valid || busy} onClick={() => void save()}>
          {block ? "Save" : "Add"}
        </Button>
        {block ? (
          <>
            <Button variant="ghost" size="sm" icon="trash" aria-label={`Delete ${block.title}`} disabled={busy} onClick={() => setConfirming(true)} />
            <Button variant="ghost" size="sm" aria-label={`Move ${block.title} up`} disabled={!props.canUp || busy} onClick={() => onMove?.(-1)}>
              Up
            </Button>
            <Button variant="ghost" size="sm" aria-label={`Move ${block.title} down`} disabled={!props.canDown || busy} onClick={() => onMove?.(1)}>
              Down
            </Button>
          </>
        ) : (
          <Button variant="ghost" size="sm" onClick={onDone}>
            Cancel
          </Button>
        )}
      </div>
      {confirming && block && (
        <Confirm
          title="Delete this block?"
          body={`"${block.title}" stops appearing in newly generated days. Tasks already created stay as they are.`}
          confirmLabel="Delete block"
          danger
          onConfirm={() => run(() => api.deleteBlock(block.id), "Block deleted.")}
          onClose={() => setConfirming(false)}
        />
      )}
    </div>
  );
}
