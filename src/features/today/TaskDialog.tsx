import { useState } from "react";
import { Button } from "../../components/Button";
import { Dialog } from "../../components/Dialog";
import { Field, Select, TextArea, TextInput } from "../../components/Form";
import { api } from "../../lib/api";
import { CATEGORY_LABEL } from "../../lib/format";
import { useAction } from "../../lib/store";
import type { Slot, Task, TaskCategory } from "../../lib/types";

const CATEGORIES = Object.entries(CATEGORY_LABEL).map(([value, label]) => ({ value, label }));
const SLOTS = [
  { value: "workday", label: "Workday" },
  { value: "night", label: "Night" },
  { value: "any", label: "Any time" },
];
const PRIORITIES = [
  { value: "1", label: "High" },
  { value: "2", label: "Normal" },
  { value: "3", label: "Low" },
];

/** Create (with `date`) or edit (with `task`) a task. */
export function TaskDialog({ task, date, onClose }: { task?: Task; date?: string | null; onClose: () => void }) {
  const { run, busy } = useAction();
  const [title, setTitle] = useState(task?.title ?? "");
  const [description, setDescription] = useState(task?.description ?? "");
  const [category, setCategory] = useState<TaskCategory>(task?.category ?? "java");
  const [estimate, setEstimate] = useState(String(task?.estimatedMinutes ?? 25));
  const [priority, setPriority] = useState(String(task?.priority ?? 2));
  const [slot, setSlot] = useState<Slot>(task?.slot ?? "any");
  const est = Number(estimate);
  const valid = title.trim().length > 0 && Number.isInteger(est) && est >= 5 && est <= 600;

  const save = async () => {
    const common = { title, description, category, estimatedMinutes: est, priority: Number(priority), slot };
    const r = task
      ? await run(() => api.updateTask(task.id, common), "Task updated.")
      : await run(() => api.createTask({ ...common, planDate: date ?? undefined }), "Task added.");
    if (r) onClose();
  };

  return (
    <Dialog
      title={task ? "Edit task" : "Add a task"}
      onClose={onClose}
      footer={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" disabled={!valid || busy} onClick={save}>
            {task ? "Save" : "Add task"}
          </Button>
        </>
      }
    >
      <form
        className="form-grid"
        onSubmit={(e) => {
          e.preventDefault();
          if (valid) void save();
        }}
      >
        <Field label="Title" className="span-2">
          {(id) => <TextInput id={id} data-autofocus value={title} onChange={(e) => setTitle(e.target.value)} placeholder="e.g. Implement Splitwise balance simplification" />}
        </Field>
        <Field label="Details" className="span-2">
          {(id) => <TextArea id={id} rows={2} value={description} onChange={(e) => setDescription(e.target.value)} />}
        </Field>
        <Field label="Category">{(id) => <Select id={id} value={category} options={CATEGORIES} onChange={(e) => setCategory(e.target.value as TaskCategory)} />}</Field>
        <Field label="Estimated minutes">{(id) => <TextInput id={id} type="number" min={5} max={600} step={5} value={estimate} onChange={(e) => setEstimate(e.target.value)} />}</Field>
        <Field label="When">{(id) => <Select id={id} value={slot} options={SLOTS} onChange={(e) => setSlot(e.target.value as Slot)} />}</Field>
        <Field label="Priority">{(id) => <Select id={id} value={priority} options={PRIORITIES} onChange={(e) => setPriority(e.target.value)} />}</Field>
        <button type="submit" hidden />
      </form>
    </Dialog>
  );
}
