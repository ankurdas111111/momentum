import type { ReactNode } from "react";
import { Button } from "../../components/Button";

export function SectionShell({ title, description, children }: { title: string; description?: ReactNode; children: ReactNode }) {
  return (
    <section className="settings-section" aria-labelledby="settings-heading">
      <header>
        <h2 id="settings-heading">{title}</h2>
        {description && <p>{description}</p>}
      </header>
      {children}
    </section>
  );
}

/** Save / discard row used by sections that edit the shared preferences draft. */
export function SaveBar({ dirty, busy, onSave, onDiscard, blocked }: { dirty: boolean; busy: boolean; onSave: () => void; onDiscard: () => void; blocked?: string }) {
  return (
    <div className="settings-actions">
      <Button variant="primary" disabled={!dirty || busy || Boolean(blocked)} onClick={onSave}>
        Save
      </Button>
      {dirty && <Button variant="ghost" onClick={onDiscard}>Discard changes</Button>}
      <span className="xs muted" role="status">
        {blocked ?? (dirty ? "You have unsaved changes." : "All changes saved.")}
      </span>
    </div>
  );
}
