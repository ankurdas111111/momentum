import type { ChecklistEntry, ItemLink, ItemPatch, LearningItem } from "../../lib/types";

/** Editable copy of an item. Checklist toggles save immediately; everything else saves with "Save". */
export interface Draft {
  id: string;
  stage: number;
  understanding: number | null;
  confidence: number | null;
  evidence: string;
  notes: string;
  mistakes: string;
  example: string;
  links: ItemLink[];
  relatedItemId: string;
  checklist: ChecklistEntry[];
}

export function toDraft(item: LearningItem): Draft {
  return {
    id: item.id,
    stage: item.stage,
    understanding: item.understanding,
    confidence: item.confidence,
    evidence: item.evidence,
    notes: item.notes,
    mistakes: item.mistakes,
    example: item.example,
    links: item.links.map((l) => ({ ...l })),
    relatedItemId: item.relatedItemId ?? "",
    checklist: item.checklist,
  };
}

/** Rows with neither label nor URL are dropped (the backend rejects them). */
export function cleanLinks(links: ItemLink[]): ItemLink[] {
  return links.filter((l) => l.label.trim() !== "" || l.url.trim() !== "");
}

function sameLinks(a: ItemLink[], b: ItemLink[]): boolean {
  return a.length === b.length && a.every((l, i) => l.label === b[i]?.label && l.url === b[i]?.url && l.kind === b[i]?.kind);
}

const TEXT_KEYS = ["evidence", "notes", "mistakes", "example"] as const;

/** Only the fields that differ from the saved item. Empty object = nothing to save. */
export function buildPatch(item: LearningItem, d: Draft): ItemPatch {
  const p: ItemPatch = {};
  if (d.stage !== item.stage) p.stage = d.stage;
  if (d.understanding !== null && d.understanding !== item.understanding) p.understanding = d.understanding;
  if (d.confidence !== null && d.confidence !== item.confidence) p.confidence = d.confidence;
  for (const k of TEXT_KEYS) if (d[k] !== item[k]) p[k] = d[k];
  const links = cleanLinks(d.links);
  if (!sameLinks(links, item.links)) p.links = links;
  if (d.relatedItemId !== (item.relatedItemId ?? "")) p.relatedItemId = d.relatedItemId;
  return p;
}
