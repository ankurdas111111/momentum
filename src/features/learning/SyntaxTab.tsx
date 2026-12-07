import { useState } from "react";
import { EmptyState } from "../../components/Display";
import { TextInput } from "../../components/Form";
import { SYNTAX_SNIPPETS } from "./syntax";

export function SyntaxTab() {
  const [query, setQuery] = useState("");
  const q = query.trim().toLowerCase();
  const shown = q
    ? SYNTAX_SNIPPETS.filter((s) => `${s.title} ${s.when} ${s.code}`.toLowerCase().includes(q))
    : SYNTAX_SNIPPETS;

  return (
    <>
      <div className="syntax-search">
        <TextInput type="search" aria-label="Search syntax snippets" placeholder="Search snippets (record, stream, builder…)" value={query} onChange={(e) => setQuery(e.target.value)} />
      </div>
      {shown.length === 0 ? (
        <EmptyState title="No snippet matches">Try a shorter word, like “stream” or “enum”.</EmptyState>
      ) : (
        <div className="stack" style={{ gap: 16 }}>
          {shown.map((s) => (
            <article key={s.id} className="panel panel-pad" aria-label={s.title}>
              <h3 className="snippet-title">{s.title}</h3>
              <p className="small muted" style={{ margin: "4px 0 12px" }}>
                {s.when}
              </p>
              <pre className="selectable code-block" tabIndex={0}>
                <code>{s.code}</code>
              </pre>
            </article>
          ))}
        </div>
      )}
    </>
  );
}
