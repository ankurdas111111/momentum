import { Button } from "../../components/Button";
import { Check, Select, TextInput } from "../../components/Form";
import type { Difficulty } from "../../lib/types";
import { DIFFICULTIES, isDifficulty, type Facets } from "./shared";

export function FilterBar({
  patterns,
  masteryLabels,
  facets,
  search,
  active,
  onFacets,
  onSearch,
  onClear,
}: {
  patterns: string[];
  masteryLabels: string[];
  facets: Facets;
  search: string;
  active: boolean;
  onFacets: (patch: Facets) => void;
  onSearch: (text: string) => void;
  onClear: () => void;
}) {
  return (
    <div className="dsa-filters" role="search" aria-label="Filter problems">
      <TextInput
        className="input dsa-search"
        type="search"
        aria-label="Search problems"
        placeholder="Search title or platform"
        value={search}
        onChange={(e) => onSearch(e.target.value)}
      />
      <Select
        aria-label="Pattern"
        value={facets.pattern ?? ""}
        options={[{ value: "", label: "All patterns" }, ...patterns.map((p) => ({ value: p, label: p }))]}
        onChange={(e) => onFacets({ pattern: e.target.value || undefined })}
      />
      <Select
        aria-label="Difficulty"
        value={facets.difficulty ?? ""}
        options={[{ value: "", label: "Any difficulty" }, ...DIFFICULTIES]}
        onChange={(e) => {
          const v = e.target.value;
          const d: Difficulty | undefined = isDifficulty(v) ? v : undefined;
          onFacets({ difficulty: d });
        }}
      />
      <Select
        aria-label="Mastery"
        value={facets.mastery === undefined ? "" : String(facets.mastery)}
        options={[{ value: "", label: "Any mastery" }, ...masteryLabels.map((l, i) => ({ value: String(i), label: `${i} · ${l}` }))]}
        onChange={(e) => onFacets({ mastery: e.target.value === "" ? undefined : Number(e.target.value) })}
      />
      <Check label="Revision due" checked={facets.dueOnly ?? false} onChange={(v) => onFacets({ dueOnly: v })} />
      <Check label="Unsolved" checked={facets.unsolvedOnly ?? false} onChange={(v) => onFacets({ unsolvedOnly: v })} />
      <Check label="Weak patterns" checked={facets.weakOnly ?? false} onChange={(v) => onFacets({ weakOnly: v })} />
      {active && (
        <Button variant="ghost" size="sm" icon="x" onClick={onClear}>
          Clear filters
        </Button>
      )}
    </div>
  );
}
