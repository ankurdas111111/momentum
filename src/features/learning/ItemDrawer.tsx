import { useCallback, useMemo, useRef, useState } from "react";
import { Button } from "../../components/Button";
import { Confirm, Drawer } from "../../components/Dialog";
import { Badge, ErrorState, LevelPips, Skeleton } from "../../components/Display";
import { Field, Rating, TextArea } from "../../components/Form";
import { api } from "../../lib/api";
import { useAction, useQuery } from "../../lib/store";
import type { LearningItem } from "../../lib/types";
import { ChecklistSection } from "./ChecklistSection";
import { buildPatch, cleanLinks, toDraft, type Draft } from "./draft";
import { KIND_LABEL, levelName } from "./levels";
import { LinksEditor } from "./LinksEditor";
import { RelatedLld } from "./RelatedLld";
import { ReviewPanel } from "./ReviewPanel";
import { StagePicker } from "./StagePicker";

const RATED_KINDS = ["java", "backend", "interview"];

function DrawerLoading() {
  return (
    <div className="stack" aria-busy="true" aria-label="Loading">
      <Skeleton height={18} width="70%" />
      <Skeleton height={64} />
      <Skeleton height={160} />
    </div>
  );
}

/** Edit one learning item: stage, ratings, checklist, evidence, links, revision. Shared by every learning page. */
export function ItemDrawer({ itemId, onClose }: { itemId: string; onClose: () => void }) {
  const itemQ = useQuery(() => api.getItem(itemId), [itemId]);
  const laddersQ = useQuery(() => api.getLadders());
  const { run, busy } = useAction();
  const [draft, setDraft] = useState<Draft | null>(null);
  const [confirming, setConfirming] = useState(false);

  // While the delete confirmation is up, Esc belongs to it, not to the drawer behind.
  const confirmingRef = useRef(false);
  confirmingRef.current = confirming;
  // Closing with unsaved edits asks first (review 2026-12-08: Esc or a click outside lost them silently).
  const [discarding, setDiscarding] = useState(false);
  const discardingRef = useRef(false);
  discardingRef.current = discarding;
  const dirtyRef = useRef(false);
  const close = useCallback(() => {
    if (confirmingRef.current || discardingRef.current) return;
    if (dirtyRef.current) setDiscarding(true);
    else onClose();
  }, [onClose]);

  const item: LearningItem | undefined = itemQ.data?.id === itemId ? itemQ.data : undefined;
  if (item && draft?.id !== item.id) setDraft(toDraft(item));

  const patch = useMemo(() => (item && draft ? buildPatch(item, draft) : {}), [item, draft]);
  const dirty = Object.keys(patch).length > 0;
  dirtyRef.current = dirty;
  const edit = (p: Partial<Draft>) => setDraft((d) => (d ? { ...d, ...p } : d));

  const error = (!item && itemQ.error) || (!laddersQ.data && laddersQ.error) || undefined;
  const retry = () => {
    itemQ.reload();
    laddersQ.reload();
  };

  if (!item || !draft || !laddersQ.data) {
    return (
      <Drawer title={error ? "Couldn't load" : "Loading…"} onClose={close}>
        {error ? <ErrorState error={error} onRetry={retry} /> : <DrawerLoading />}
      </Drawer>
    );
  }

  const stages = laddersQ.data.find((l) => l.kind === item.kind)?.stages ?? [];
  const pickedLevel = stages.find((s) => s.index === draft.stage)?.level ?? item.level;
  const needsEvidence =
    pickedLevel >= 4 &&
    pickedLevel > item.level &&
    draft.evidence.trim() === "" &&
    draft.example.trim() === "" &&
    cleanLinks(draft.links).length === 0;

  const save = async () => {
    const saved = await run(() => api.updateItem(item.id, patch), "Saved.");
    if (saved) onClose();
  };

  return (
    <Drawer
      title={item.title}
      subtitle={
        <span className="row">
          {KIND_LABEL[item.kind]}
          {item.custom && <Badge>Custom</Badge>}
        </span>
      }
      onClose={close}
      footer={
        <>
          {item.custom && (
            <Button variant="danger" icon="trash" disabled={busy} onClick={() => setConfirming(true)}>
              Delete
            </Button>
          )}
          <span className="grow" />
          <Button onClick={close}>Cancel</Button>
          <Button variant="primary" disabled={!dirty || busy} onClick={save}>
            Save
          </Button>
        </>
      }
    >
      {item.summary && <p className="muted selectable">{item.summary}</p>}
      {item.practicalTask && (
        <div className="task-panel">
          <div className="eyebrow">Practical task</div>
          <p className="selectable">{item.practicalTask}</p>
        </div>
      )}

      <div className="d-status">
        <span className="small" style={{ fontWeight: 600 }}>
          {item.stageLabel}
        </span>
        <LevelPips level={item.level} />
        <span className="small muted">
          Level {item.level}: {levelName(item.level)}
        </span>
        {item.reviewDue && <Badge tone="warn">Review due</Badge>}
      </div>

      <div className="d-sec">
        <StagePicker stages={stages} value={draft.stage} onChange={(stage) => edit({ stage })} needsEvidence={needsEvidence} />
      </div>

      <div className="d-sec rating-grid">
        {RATED_KINDS.includes(item.kind) && (
          <div className="stack-sm">
            <span className="field-label">Understanding</span>
            <Rating label="Understanding, 1 to 5" value={draft.understanding} onChange={(v) => edit({ understanding: v })} />
          </div>
        )}
        <div className="stack-sm">
          <span className="field-label">Confidence</span>
          <Rating label="Confidence, 1 to 5" value={draft.confidence} onChange={(v) => edit({ confidence: v })} />
        </div>
      </div>

      {draft.checklist.length > 0 && <ChecklistSection itemId={item.id} entries={draft.checklist} onEntries={(checklist) => edit({ checklist })} />}

      <div className="d-sec stack">
        <Field label="Evidence" hint="What you built or explained. Required from Independent stages.">
          {(id) => <TextArea id={id} rows={3} value={draft.evidence} onChange={(e) => edit({ evidence: e.target.value })} />}
        </Field>
        <Field label="Notes">{(id) => <TextArea id={id} rows={3} value={draft.notes} onChange={(e) => edit({ notes: e.target.value })} />}</Field>
        <Field label="Common mistakes">{(id) => <TextArea id={id} rows={2} value={draft.mistakes} onChange={(e) => edit({ mistakes: e.target.value })} />}</Field>
        <Field label="Practical example / snippet">
          {(id) => <TextArea id={id} code rows={6} spellCheck={false} value={draft.example} onChange={(e) => edit({ example: e.target.value })} />}
        </Field>
      </div>

      <LinksEditor links={draft.links} onChange={(links) => edit({ links })} />
      {item.kind === "java" && <RelatedLld value={draft.relatedItemId} onChange={(relatedItemId) => edit({ relatedItemId })} />}
      <ReviewPanel item={item} onReviewed={(r) => edit({ confidence: r.confidence })} />

      {confirming && (
        <Confirm
          title="Delete this item?"
          body="It is removed from your lists and roadmap progress on every device."
          confirmLabel="Delete item"
          danger
          onConfirm={async () => {
            const ok = await run(async () => {
              await api.deleteItem(item.id);
              return true;
            }, "Item deleted.");
            if (ok) onClose();
          }}
          onClose={() => setConfirming(false)}
        />
      )}
      {discarding && (
        <Confirm
          title="Discard your changes?"
          body="The edits to this item haven't been saved."
          confirmLabel="Discard changes"
          danger
          onConfirm={onClose}
          onClose={() => setDiscarding(false)}
        />
      )}
    </Drawer>
  );
}
