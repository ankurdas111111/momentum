import { useState } from "react";
import { Button } from "../../components/Button";
import { EmptyState, ErrorState, LevelPips, PageSkeleton, Progress } from "../../components/Display";
import { Icon } from "../../components/Icon";
import { api } from "../../lib/api";
import { useQuery } from "../../lib/store";
import type { LearningItem } from "../../lib/types";
import { PlanSetupDialog } from "../setup/PlanSetupDialog";
import { AddItemDialog } from "./AddItemDialog";
import { ItemDrawer } from "./ItemDrawer";
import { useOpenItem } from "./useOpenItem";
import "./learning.css";
import { ReferenceNote } from "../../components/ReferenceNote";

// `stage` = the lowest capstone level (ladder.rs CAPSTONE) that implies the step is done, so the stage
// label and the circles never disagree (audit 2026-12-07: "Designed" next to an empty Design circle).
const STEPS = [
  { key: "requirements", short: "Req", full: "Requirements", stage: 1 },
  { key: "design", short: "Design", full: "Design", stage: 2 },
  { key: "implementation", short: "Impl", full: "Implementation", stage: 3 },
  { key: "tests", short: "Tests", full: "Test coverage", stage: 4 },
  { key: "edge_cases", short: "Edge", full: "Edge cases", stage: 4 },
  { key: "evidence", short: "Evidence", full: "Completion evidence", stage: 4 },
  { key: "explanation", short: "Explain", full: "Interview explanation", stage: 5 },
];

function StepMark({ done, label }: { done: boolean; label: string }) {
  return (
    <span className={`step-mark ${done ? "done" : ""}`} title={`${label}: ${done ? "done" : "not done"}`}>
      {done && <Icon name="check" size={11} />}
      <span className="sr-only">
        {label}: {done ? "done" : "not done"}
      </span>
    </span>
  );
}

function FeatureRow({ item, onOpen }: { item: LearningItem; onOpen: () => void }) {
  return (
    <tr
      className="clickable"
      tabIndex={0}
      onClick={onOpen}
      onKeyDown={(e) => {
        if (e.target === e.currentTarget && (e.key === "Enter" || e.key === " ")) {
          e.preventDefault();
          onOpen();
        }
      }}
    >
      <td>
        <div className="item-title">{item.title}</div>
        {item.summary && <div className="item-sub">{item.summary}</div>}
      </td>
      {STEPS.map((s) => (
        <td key={s.key} className="step-cell">
          <StepMark done={(item.checklist.find((c) => c.key === s.key)?.done ?? false) || item.level >= s.stage} label={s.full} />
        </td>
      ))}
      <td>
        <div className="small">{item.stageLabel}</div>
        <LevelPips level={item.level} />
      </td>
    </tr>
  );
}

export default function CapstonePage() {
  const { data, error, reload } = useQuery(() => api.listItems(["capstone"]));
  const [adding, setAdding] = useState(false);
  const [editing, setEditing] = useState(false);
  const { openId, open, close } = useOpenItem();
  const setup = useQuery(() => api.getStudySetup());
  const s = setup.data?.setup;
  const status = s?.capstoneStatus ?? "suggested";

  let body;
  if (error && !data) body = <ErrorState error={error} onRetry={reload} />;
  else if (!data) body = <PageSkeleton />;
  else if (data.length === 0) body = <EmptyState title="No capstone features yet">Add the first feature of the ledger to start tracking it.</EmptyState>;
  else {
    const built = data.filter((i) => i.level >= 4).length;
    const explained = data.filter((i) => i.level >= 5).length;
    body = (
      <>
        <div className="capstone-summary">
          <p>
            <strong className="num">{built}</strong> of <span className="num">{data.length}</span> features implemented and tested ·{" "}
            <strong className="num">{explained}</strong> explained
          </p>
          <Progress value={built} max={data.length} label="Features implemented and tested" />
        </div>
        <div className="panel table-wrap" style={{ marginTop: 16 }}>
          <table className="table">
            <caption className="sr-only">Capstone features with their seven checklist steps</caption>
            <thead>
              <tr>
                <th scope="col">Feature</th>
                {STEPS.map((s) => (
                  <th key={s.key} scope="col" className="step-cell" title={s.full}>
                    <span aria-hidden>{s.short}</span>
                    <span className="sr-only">{s.full}</span>
                  </th>
                ))}
                <th scope="col">Stage</th>
              </tr>
            </thead>
            <tbody>
              {data.map((it) => (
                <FeatureRow key={it.id} item={it} onOpen={() => open(it.id)} />
              ))}
            </tbody>
          </table>
        </div>
      </>
    );
  }

  return (
    <>
      <header className="page-head">
        <div>
          {status === "custom" && s ? (
            <>
              <h1 className="page-title">Capstone: {s.capstoneName}</h1>
              <p className="page-sub" style={{ maxWidth: 680 }}>
                {s.capstoneSummary || "Your own project. Features are built in the order listed below."}
                {s.capstoneStack && <span className="muted"> · {s.capstoneStack}</span>}
              </p>
            </>
          ) : (
            <>
              <h1 className="page-title">{status === "undecided" ? "Capstone" : "Capstone: Wallet & Payment Ledger"}</h1>
              <p className="page-sub" style={{ maxWidth: 680 }}>
                {status === "undecided"
                  ? "Not decided yet. Pick the suggested project below or describe your own."
                  : "A Java and Spring Boot service that holds wallets and moves money between them. The scope stays small on purpose: a double-entry ledger, idempotent transfers and transactional integrity matter more than feature count."}
              </p>
            </>
          )}
        </div>
        <div className="row">
          <Button variant={status === "undecided" ? "primary" : "ghost"} onClick={() => setEditing(true)}>
            {status === "undecided" ? "Decide project" : "Change project"}
          </Button>
          {status !== "undecided" && (
            <Button variant="ghost" icon="plus" onClick={() => setAdding(true)}>
              Add feature
            </Button>
          )}
        </div>
      </header>
      <ReferenceNote />

      {status === "undecided" && (
        <div className="banner" role="note" style={{ marginBottom: 16 }}>
          <Icon name="capstone" />
          <div className="grow">
            <strong>Suggested project: Wallet & Payment Ledger.</strong> Its features are listed below. Choose it as is, or describe your own project and list its
            features; your plan then works through them in order.
          </div>
        </div>
      )}

      {body}

      {openId && <ItemDrawer itemId={openId} onClose={close} />}
      {editing && <PlanSetupDialog section="capstone" onClose={() => setEditing(false)} />}
      {adding && <AddItemDialog kind="capstone" heading="Add a capstone feature" onCreated={(item) => open(item.id)} onClose={() => setAdding(false)} />}
    </>
  );
}
