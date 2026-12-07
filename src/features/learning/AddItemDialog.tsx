import { useState } from "react";
import { Button } from "../../components/Button";
import { Dialog } from "../../components/Dialog";
import { Field, TextArea, TextInput } from "../../components/Form";
import { api } from "../../lib/api";
import { useAction } from "../../lib/store";
import type { ItemKind, LearningItem, NewItem } from "../../lib/types";

/** Create a custom item of one kind (title required, the rest optional). */
export function AddItemDialog({ kind, heading, onCreated, onClose }: { kind: ItemKind; heading: string; onCreated: (item: LearningItem) => void; onClose: () => void }) {
  const { run, busy } = useAction();
  const [title, setTitle] = useState("");
  const [summary, setSummary] = useState("");
  const [task, setTask] = useState("");
  const valid = title.trim().length > 0;

  const save = async () => {
    const input: NewItem = { kind, title: title.trim() };
    if (summary.trim()) input.summary = summary.trim();
    if (task.trim()) input.practicalTask = task.trim();
    const created = await run(() => api.createItem(input), "Added.");
    if (created) {
      onClose();
      onCreated(created);
    }
  };

  return (
    <Dialog
      title={heading}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" disabled={!valid || busy} onClick={save}>
            Add
          </Button>
        </>
      }
    >
      <form
        className="stack"
        onSubmit={(e) => {
          e.preventDefault();
          if (valid && !busy) void save();
        }}
      >
        <Field label="Title">{(id) => <TextInput id={id} data-autofocus value={title} onChange={(e) => setTitle(e.target.value)} />}</Field>
        <Field label="Summary" hint="Optional. One or two lines on what it is.">
          {(id) => <TextArea id={id} rows={2} value={summary} onChange={(e) => setSummary(e.target.value)} />}
        </Field>
        <Field label="Practical task" hint="Optional. What you will build or explain to count it as done.">
          {(id) => <TextArea id={id} rows={2} value={task} onChange={(e) => setTask(e.target.value)} />}
        </Field>
        <button type="submit" hidden />
      </form>
    </Dialog>
  );
}
