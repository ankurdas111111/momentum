import { useApp } from "../app/nav";
import { api } from "../lib/api";
import { useQuery } from "../lib/store";
import { Button } from "./Button";
import { Icon } from "./Icon";

/** Built-in topic pages are reference material once a plan is uploaded: their stages don't move the plan
 *  (audit 2026-12-09, F-IA-global-01). Says so once, at the top, with a way back to the plan. */
export function ReferenceNote() {
  const plan = useQuery(() => api.getMyPlan());
  const { go } = useApp();
  if (!plan.data?.steps.length) return null;
  return (
    <div className="banner reference-note" role="note">
      <Icon name="layers" size={16} />
      <span className="small grow">
        Reference material. Your uploaded plan drives Today, Progress and Analytics; stages marked here are kept for
        your notes and don't move the plan.
      </span>
      <Button size="sm" variant="ghost" onClick={() => go("plan")}>
        Open My plan
      </Button>
    </div>
  );
}
