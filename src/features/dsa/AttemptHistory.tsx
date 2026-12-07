import { Button } from "../../components/Button";
import { Badge, Skeleton } from "../../components/Display";
import { api } from "../../lib/api";
import { minutes, plural, shortDate } from "../../lib/format";
import { useQuery } from "../../lib/store";

/** Newest first, as returned by the backend. */
export function AttemptHistory({ problemId }: { problemId: string }) {
  const { data, error, reload } = useQuery(() => api.listAttempts(problemId), [problemId]);

  if (error && !data) {
    return (
      <div className="stack-sm" role="alert">
        <span className="error-text">{error.message}</span>
        <Button size="sm" onClick={reload}>
          Try again
        </Button>
      </div>
    );
  }
  if (!data) return <Skeleton height={56} />;
  if (data.length === 0) return <p className="muted small">No attempts yet. Log the first one above; mastery is computed from your attempts.</p>;

  return (
    <ul style={{ listStyle: "none", margin: 0, padding: 0 }}>
      {data.map((a) => (
        <li key={a.id} className="attempt-item">
          <div className="row">
            <span style={{ fontWeight: 550 }} className="num">
              {shortDate(a.attemptedOn)}
            </span>
            <Badge tone="accent">{a.outcomeLabel}</Badge>
          </div>
          <div className="attempt-meta num">
            <span>{a.solved ? "Solved" : "Not solved"}</span>
            <span>{minutes(a.minutes)}</span>
            <span>{plural(a.hintsUsed, "hint")}</span>
            {a.solutionViewed && <span>Solution viewed</span>}
            {a.explained && <span>Explained independently</span>}
            <span>Confidence {a.confidence}/5</span>
          </div>
          {a.mistakes && (
            <p className="attempt-note selectable">
              <strong>Mistakes: </strong>
              {a.mistakes}
            </p>
          )}
          {a.insight && (
            <p className="attempt-note selectable">
              <strong>Insight: </strong>
              {a.insight}
            </p>
          )}
        </li>
      ))}
    </ul>
  );
}
