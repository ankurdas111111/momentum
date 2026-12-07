import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useApp } from "../../app/nav";
import { TrackSection } from "../plan/PlanPage";
import { Button } from "../../components/Button";
import { EmptyState, ErrorState, PageSkeleton } from "../../components/Display";
import { api } from "../../lib/api";
import { dayString } from "../../lib/format";
import { useQuery } from "../../lib/store";
import type { DsaFilter, DsaProblem } from "../../lib/types";
import { AddProblemDialog } from "./AddProblemDialog";
import { FilterBar } from "./FilterBar";
import { PatternGrid } from "./PatternGrid";
import { ProblemDrawer } from "./ProblemDrawer";
import { ProblemTable } from "./ProblemTable";
import { tidy, type Facets } from "./shared";
import "./dsa.css";

function useDebounced<T>(value: T, ms: number): T {
  const [v, setV] = useState(value);
  useEffect(() => {
    const t = setTimeout(() => setV(value), ms);
    return () => clearTimeout(t);
  }, [value, ms]);
  return v;
}

export default function DsaPage() {
  const { params } = useApp();
  const plan = useQuery(() => api.getMyPlan());
  const dsaPlan = plan.data?.tracks.find((t) => t.track === "dsa");
  const [facets, setFacets] = useState<Facets>(() => tidy(params.dsaFilter ?? {}));
  const [searchText, setSearchText] = useState(params.dsaFilter?.search ?? "");
  const search = useDebounced(searchText.trim(), 200);
  const [adding, setAdding] = useState(false);
  const [selected, setSelected] = useState<DsaProblem | null>(null);
  const today = dayString(new Date());

  const filter = useMemo<DsaFilter>(() => (search ? { ...facets, search } : facets), [facets, search]);
  const { data, error, reload } = useQuery(() => api.getDsa(filter), [JSON.stringify(filter)]);

  const openedFromLink = useRef(false);
  useEffect(() => {
    if (openedFromLink.current || !params.problemId || !data) return;
    openedFromLink.current = true;
    const match = data.problems.find((p) => p.id === params.problemId);
    if (match) setSelected(match);
  }, [data, params.problemId]);

  const closeAdd = useCallback(() => setAdding(false), []);
  const closeDrawer = useCallback(() => setSelected(null), []);
  const clearFilters = () => {
    setFacets({});
    setSearchText("");
  };

  if (error && !data) return <ErrorState error={error} onRetry={reload} />;
  if (!data) return <PageSkeleton />;

  const patternNames = data.patterns.map((p) => p.pattern);
  const totalProblems = data.patterns.reduce((sum, p) => sum + p.problems, 0);
  const filtering = Object.keys(facets).length > 0 || searchText.trim() !== "";
  // The drawer keeps showing a problem even when the current filters hide it (e.g. after its revision is logged).
  const open = selected ? (data.problems.find((p) => p.id === selected.id) ?? selected) : null;

  const problemLog = (
    <>
      <PatternGrid patterns={data.patterns} selected={facets.pattern} onSelect={(pattern) => setFacets((f) => tidy({ ...f, pattern }))} />
      <FilterBar
        patterns={patternNames}
        masteryLabels={data.masteryLabels}
        facets={facets}
        search={searchText}
        active={filtering}
        onFacets={(patch) => setFacets((f) => tidy({ ...f, ...patch }))}
        onSearch={setSearchText}
        onClear={clearFilters}
      />
      {data.problems.length === 0 ? (
        <div className="panel">
          <EmptyState
            title="No problems match these filters"
            action={
              <Button onClick={clearFilters}>Clear filters</Button>
            }
          >
            Try a broader search or remove a filter.
          </EmptyState>
        </div>
      ) : (
        <ProblemTable problems={data.problems} today={today} onOpen={setSelected} />
      )}
      <details className="dsa-legend">
        <summary>What the mastery stages mean</summary>
        <ol start={0}>
          {data.masteryLabels.map((label) => (
            <li key={label}>{label}</li>
          ))}
        </ol>
      </details>
    </>
  );

  return (
    <>
      <header className="page-head">
        <div>
          <h1 className="page-title">DSA</h1>
          <p className="page-sub">
            {dsaPlan
              ? "Your DSA plan, step by step. Tick a step when it's done; Today then shows the next one."
              : "C++ problems. Mastery comes from your latest attempt, so exposure never counts as mastery."}
          </p>
        </div>
        {!dsaPlan && (
          <Button variant="primary" icon="plus" onClick={() => setAdding(true)}>
            Add problem
          </Button>
        )}
      </header>

      {dsaPlan && plan.data && <TrackSection track={dsaPlan} plan={plan.data} hideHeading />}

      {dsaPlan ? (
        <details className="dsa-log" open={totalProblems > 0}>
          <summary>
            Problem log (optional){totalProblems > 0 ? ` · ${totalProblems} ${totalProblems === 1 ? "problem" : "problems"}` : ""}
          </summary>
          <p className="xs muted">Log a single problem only if you want its mastery and revision dates tracked. Your plan works without it.</p>
          <Button size="sm" icon="plus" onClick={() => setAdding(true)}>
            Add problem
          </Button>
          {totalProblems > 0 && problemLog}
        </details>
      ) : totalProblems === 0 ? (
        <div className="panel">
          <EmptyState
            title="Add the first problem you solve tonight"
            action={
              <Button variant="primary" icon="plus" onClick={() => setAdding(true)}>
                Add problem
              </Button>
            }
          >
            Log what you solved and how it went. Mastery and revision dates are worked out from your attempts.
          </EmptyState>
        </div>
      ) : (
        problemLog
      )}

      {adding && (
        <AddProblemDialog
          patterns={patternNames}
          onClose={closeAdd}
          onCreated={(p) => {
            setAdding(false);
            setSelected(p);
          }}
        />
      )}
      {open && <ProblemDrawer key={open.id} problem={open} patterns={patternNames} today={today} onChange={setSelected} onClose={closeDrawer} />}
    </>
  );
}
