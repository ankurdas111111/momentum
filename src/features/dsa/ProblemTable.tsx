import { Badge, LevelPips } from "../../components/Display";
import { minutes, relativeDay } from "../../lib/format";
import type { DsaProblem } from "../../lib/types";
import { DIFFICULTY_LABEL } from "./shared";

function NextRevision({ problem, today }: { problem: DsaProblem; today: string }) {
  if (!problem.nextReviewOn) return <span className="faint">{problem.attempts === 0 ? "Not attempted" : "Not scheduled"}</span>;
  return (
    <span className="row">
      <span className="num">{relativeDay(problem.nextReviewOn, today)}</span>
      {problem.reviewDue && <Badge tone="warn">Due</Badge>}
    </span>
  );
}

export function ProblemTable({ problems, today, onOpen }: { problems: DsaProblem[]; today: string; onOpen: (p: DsaProblem) => void }) {
  return (
    <div className="panel table-wrap">
      <table className="table dsa-table">
        <thead>
          <tr>
            <th scope="col">Problem</th>
            <th scope="col">Pattern</th>
            <th scope="col">Difficulty</th>
            <th scope="col">Mastery</th>
            <th scope="col">Attempts</th>
            <th scope="col">Next revision</th>
          </tr>
        </thead>
        <tbody>
          {problems.map((p) => (
            <tr
              key={p.id}
              className="clickable"
              tabIndex={0}
              onClick={() => onOpen(p)}
              onKeyDown={(e) => {
                if (e.target === e.currentTarget && (e.key === "Enter" || e.key === " ")) {
                  e.preventDefault();
                  onOpen(p);
                }
              }}
            >
              <td className="title-cell">
                <div style={{ fontWeight: 550 }}>{p.title}</div>
                {p.platform && <div className="xs faint">{p.platform}</div>}
              </td>
              <td>{p.pattern}</td>
              <td>
                <Badge>{DIFFICULTY_LABEL[p.difficulty]}</Badge>
              </td>
              <td>
                <LevelPips level={p.mastery} label={p.masteryLabel} />
              </td>
              <td className="num">
                {p.attempts}
                {p.attempts > 0 && <span className="faint"> · {minutes(p.totalMinutes)}</span>}
              </td>
              <td>
                <NextRevision problem={p} today={today} />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
