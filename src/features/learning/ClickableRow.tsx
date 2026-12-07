import type { KeyboardEvent, ReactNode } from "react";

/** A row that opens something: reachable with Tab, activated with Enter or Space. */
export function ClickableRow({ onOpen, className = "", children }: { onOpen: () => void; className?: string; children: ReactNode }) {
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.target !== e.currentTarget) return;
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      onOpen();
    }
  };
  return (
    <div role="button" tabIndex={0} className={`item-row ${className}`} onClick={onOpen} onKeyDown={onKeyDown}>
      {children}
    </div>
  );
}
