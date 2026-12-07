import { useState } from "react";
import { Button } from "../../components/Button";
import { Field, TextArea } from "../../components/Form";
import { api } from "../../lib/api";
import { useAction } from "../../lib/store";
import type { WeekReview } from "../../lib/types";

/** Mount with `key={weekStart}` so switching weeks starts from that week's saved notes. */
export function ReflectionForm({ review }: { review: WeekReview }) {
  const { run, busy } = useAction();
  const [wentWell, setWentWell] = useState(review.wentWell);
  const [wasHard, setWasHard] = useState(review.wasHard);
  const [nextFocus, setNextFocus] = useState(review.nextFocus);
  const dirty = wentWell !== review.wentWell || wasHard !== review.wasHard || nextFocus !== review.nextFocus;

  return (
    <section aria-labelledby="wr-reflect">
      <h2 id="wr-reflect" className="section-title">
        Reflection
      </h2>
      <form
        className="panel panel-pad stack"
        onSubmit={(e) => {
          e.preventDefault();
          void run(() => api.saveWeekNotes({ weekStart: review.weekStart, wentWell, wasHard, nextFocus }), "Reflection saved.");
        }}
      >
        <Field label="What went well">{(id) => <TextArea id={id} rows={2} value={wentWell} onChange={(e) => setWentWell(e.target.value)} />}</Field>
        <Field label="What was hard">{(id) => <TextArea id={id} rows={2} value={wasHard} onChange={(e) => setWasHard(e.target.value)} />}</Field>
        <Field label="Next week's focus">{(id) => <TextArea id={id} rows={2} value={nextFocus} onChange={(e) => setNextFocus(e.target.value)} />}</Field>
        <div className="row">
          <Button type="submit" variant="primary" disabled={!dirty || busy}>
            Save reflection
          </Button>
          {!dirty && <span className="xs faint">Saved</span>}
        </div>
      </form>
    </section>
  );
}
