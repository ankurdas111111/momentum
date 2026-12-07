import { useState } from "react";
import { Button } from "../../components/Button";
import { Rating } from "../../components/Form";
import { api } from "../../lib/api";
import { dayString, relativeDay, shortDate } from "../../lib/format";
import { useAction } from "../../lib/store";
import type { LearningItem } from "../../lib/types";

/** Revision schedule plus "Mark reviewed" (confidence 1-5 sets the next interval). */
export function ReviewPanel({ item, onReviewed }: { item: LearningItem; onReviewed: (item: LearningItem) => void }) {
  const { run, busy } = useAction();
  const [confidence, setConfidence] = useState(item.confidence ?? 3);
  const today = dayString(new Date());
  const next = item.nextReviewOn;

  return (
    <div className="d-sec">
      <div className="d-sec-title">Revision</div>
      <div className="small">
        {next ? (
          <>
            Next review {relativeDay(next, today)} <span className="faint">({shortDate(next)})</span>
          </>
        ) : (
          <span className="muted">Reviews are scheduled once you reach Understanding.</span>
        )}
      </div>
      <div className="small muted" style={{ marginTop: 2 }}>
        {item.lastReviewedOn ? `Last reviewed ${relativeDay(item.lastReviewedOn, today)}.` : "Not reviewed yet."}
      </div>
      <div className="row-wrap" style={{ marginTop: 10 }}>
        <span className="small muted">How well did you recall it?</span>
        <Rating label="Confidence after review" value={confidence} onChange={setConfidence} />
        <Button
          size="sm"
          icon="check"
          disabled={busy}
          onClick={async () => {
            const r = await run(() => api.reviewItem(item.id, confidence), "Review recorded.");
            if (r) onReviewed(r);
          }}
        >
          Mark reviewed
        </Button>
      </div>
    </div>
  );
}
