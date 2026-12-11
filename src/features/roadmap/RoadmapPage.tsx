import { useState } from "react";
import { Badge, ErrorState, PageSkeleton } from "../../components/Display";
import { api } from "../../lib/api";
import { useQuery } from "../../lib/store";
import type { PhaseView } from "../../lib/types";
import { ItemDrawer } from "../learning/ItemDrawer";
import { useOpenItem } from "../learning/useOpenItem";
import "../learning/learning.css";
import { MilestoneCard } from "./MilestoneCard";
import "./roadmap.css";
import { ReferenceNote } from "../../components/ReferenceNote";

/** The milestone to expand by default: first unfinished, unlocked one in the current phase. */
function currentMilestoneId(phases: PhaseView[]): string | null {
  const phase = phases.find((p) => p.isCurrent) ?? phases[0];
  const ms = phase?.milestones.find((m) => m.progress.status === "in_progress" || m.progress.status === "available");
  return ms?.progress.id ?? null;
}

export default function RoadmapPage() {
  const { data, error, reload } = useQuery(() => api.getRoadmap());
  const [toggled, setToggled] = useState<Record<string, boolean>>({});
  const { openId, open, close } = useOpenItem();

  if (error && !data) return <ErrorState error={error} onRetry={reload} />;
  if (!data) return <PageSkeleton />;

  const titles = new Map(data.flatMap((p) => p.milestones.map((m) => [m.progress.id, m.progress.title] as const)));
  const titleOf = (id: string) => titles.get(id) ?? id;
  const current = currentMilestoneId(data);

  return (
    <>
      <header className="page-head">
        <div>
          <h1 className="page-title">Roadmap</h1>
          <p className="page-sub" style={{ maxWidth: 640 }}>
            A milestone is met when every item reaches its target evidence level. Locked means recommended later, never blocked.
          </p>
        </div>
      </header>
      <ReferenceNote />

      {data.map((phase) => {
        const met = phase.milestones.filter((m) => m.progress.status === "met").length;
        return (
          <section key={phase.id} className="phase" aria-labelledby={`phase-${phase.id}`}>
            <div className="phase-head">
              <h2 id={`phase-${phase.id}`}>{phase.title}</h2>
              {phase.isCurrent && <Badge tone="accent">You are here</Badge>}
              <span className="xs faint num">
                {met} of {phase.milestones.length} milestones met
              </span>
            </div>
            {phase.summary && <p className="small muted phase-sum">{phase.summary}</p>}
            <div className="panel divided">
              {phase.milestones.map((m) => (
                <MilestoneCard
                  key={m.progress.id}
                  view={m}
                  titleOf={titleOf}
                  open={toggled[m.progress.id] ?? m.progress.id === current}
                  onToggle={() => setToggled((t) => ({ ...t, [m.progress.id]: !(t[m.progress.id] ?? m.progress.id === current) }))}
                  onOpenItem={(it) => open(it.id)}
                />
              ))}
            </div>
          </section>
        );
      })}

      {openId && <ItemDrawer itemId={openId} onClose={close} />}
    </>
  );
}
