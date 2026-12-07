import type { LearningItem, PhaseView } from "../../lib/types";

export interface ItemGroup {
  id: string;
  title: string;
  subtitle: string;
  items: LearningItem[];
}

/** Groups items by roadmap milestone (in roadmap order); items without a milestone go last. */
export function groupByMilestone(items: LearningItem[], roadmap: PhaseView[]): ItemGroup[] {
  const byMilestone = new Map<string, LearningItem[]>();
  const loose: LearningItem[] = [];
  const known = new Set(roadmap.flatMap((p) => p.milestones.map((m) => m.progress.id)));
  for (const it of items) {
    if (it.milestoneId && known.has(it.milestoneId)) {
      byMilestone.set(it.milestoneId, [...(byMilestone.get(it.milestoneId) ?? []), it]);
    } else {
      loose.push(it);
    }
  }
  const groups: ItemGroup[] = [];
  for (const phase of roadmap) {
    for (const m of phase.milestones) {
      const list = byMilestone.get(m.progress.id);
      if (list) groups.push({ id: m.progress.id, title: m.progress.title, subtitle: phase.title, items: list });
    }
  }
  if (loose.length > 0) groups.push({ id: "own", title: "Your own items", subtitle: "Not part of a milestone", items: loose });
  return groups;
}
