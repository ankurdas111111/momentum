import { useCallback, useRef, useState } from "react";
import { Button } from "../../components/Button";
import { Confirm, Drawer } from "../../components/Dialog";
import { Badge, LevelPips } from "../../components/Display";
import { api } from "../../lib/api";
import { relativeDay, shortDate } from "../../lib/format";
import { useAction } from "../../lib/store";
import type { DsaProblem } from "../../lib/types";
import { AttemptForm } from "./AttemptForm";
import { AttemptHistory } from "./AttemptHistory";
import { DetailsForm } from "./DetailsForm";
import { DIFFICULTY_LABEL } from "./shared";

export function ProblemDrawer({
  problem,
  patterns,
  today,
  onChange,
  onClose,
}: {
  problem: DsaProblem;
  patterns: string[];
  today: string;
  onChange: (p: DsaProblem) => void;
  /** Must be referentially stable: the modal hook re-binds (and re-focuses) when it changes. */
  onClose: () => void;
}) {
  const { run } = useAction();
  const [confirming, setConfirming] = useState(false);
  // While the delete confirmation is open, Esc must close only that dialog, not the drawer under it.
  const locked = useRef(false);
  locked.current = confirming;
  // Unsaved attempt or details edits ask before closing (review 2026-12-08).
  const [discarding, setDiscarding] = useState(false);
  const discardingRef = useRef(false);
  discardingRef.current = discarding;
  const dirty = useRef({ attempt: false, details: false });
  const onAttemptDirty = useCallback((d: boolean) => (dirty.current.attempt = d), []);
  const onDetailsDirty = useCallback((d: boolean) => (dirty.current.details = d), []);
  const guardedClose = useCallback(() => {
    if (locked.current || discardingRef.current) return;
    if (dirty.current.attempt || dirty.current.details) setDiscarding(true);
    else onClose();
  }, [onClose]);
  const closeConfirm = useCallback(() => setConfirming(false), []);

  const subtitle = [problem.platform, problem.pattern, DIFFICULTY_LABEL[problem.difficulty]].filter(Boolean).join(" · ");

  return (
    <Drawer
      title={problem.title}
      subtitle={subtitle}
      onClose={guardedClose}
      footer={
        <Button variant="danger" icon="trash" onClick={() => setConfirming(true)}>
          Delete problem
        </Button>
      }
    >
      <div className="dsa-summary">
        <div>
          <span className="dsa-stat-label">Mastery</span>
          <LevelPips level={problem.mastery} label={problem.masteryLabel} />
        </div>
        <div>
          <span className="dsa-stat-label">Next revision</span>
          {problem.nextReviewOn ? (
            <span className="row">
              <span className="num">
                {shortDate(problem.nextReviewOn)} ({relativeDay(problem.nextReviewOn, today)})
              </span>
              {problem.reviewDue && <Badge tone="warn">Due</Badge>}
            </span>
          ) : (
            <span className="faint">Not scheduled</span>
          )}
        </div>
        <div>
          <span className="dsa-stat-label">Confidence</span>
          {problem.confidence ? <span className="num">{problem.confidence} of 5</span> : <span className="faint">No attempts yet</span>}
        </div>
      </div>

      <section className="dsa-section" aria-label="Log an attempt">
        <h3>Log attempt</h3>
        <AttemptForm problemId={problem.id} today={today} onLogged={onChange} onDirty={onAttemptDirty} />
      </section>

      <section className="dsa-section" aria-label="Attempt history">
        <h3>Attempt history</h3>
        <AttemptHistory problemId={problem.id} />
      </section>

      <section className="dsa-section" aria-label="Problem details">
        <h3>Details</h3>
        <DetailsForm problem={problem} patterns={patterns} onSaved={onChange} onDirty={onDetailsDirty} />
      </section>

      {discarding && (
        <Confirm
          title="Discard your changes?"
          body="The attempt or details you were editing haven't been saved."
          confirmLabel="Discard changes"
          danger
          onConfirm={onClose}
          onClose={() => setDiscarding(false)}
        />
      )}
      {confirming && (
        <Confirm
          title="Delete this problem?"
          body="The problem and all of its attempts are removed on every device, and its mastery history goes with it."
          confirmLabel="Delete problem"
          danger
          onConfirm={async () => {
            const done = await run(async () => {
              await api.deleteProblem(problem.id);
              return true;
            }, "Problem deleted.");
            if (done) onClose();
          }}
          onClose={closeConfirm}
        />
      )}
    </Drawer>
  );
}
