import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { useToasts, type ToastMsg } from "../lib/store";
import { Button } from "./Button";
import { Icon } from "./Icon";

export function Badge({
  tone = "neutral",
  children,
}: {
  tone?: "neutral" | "accent" | "warn" | "success" | "danger";
  children: ReactNode;
}) {
  return (
    <span className={`badge ${tone === "neutral" ? "" : `badge-${tone}`}`}>
      {children}
    </span>
  );
}

export function Progress({
  value,
  max,
  label,
}: {
  value: number;
  max: number;
  label: string;
}) {
  const pct = max > 0 ? Math.min(100, Math.round((value / max) * 100)) : 0;
  return (
    <div
      className="progress"
      role="progressbar"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={max}
      aria-valuenow={value}
    >
      <span style={{ width: `${pct}%` }} />
    </div>
  );
}

export function Segmented<T extends string>({
  value,
  options,
  onChange,
  label,
}: {
  value: T;
  options: { value: T; label: string }[];
  onChange: (v: T) => void;
  label: string;
}) {
  const root = useRef<HTMLDivElement>(null);
  const [thumb, setThumb] = useState<{ x: number; w: number } | null>(null);
  // A sliding thumb shows the change of selection; measured from the checked button.
  useLayoutEffect(() => {
    const el = root.current;
    if (!el) return;
    const measure = () => {
      const b = el.querySelector<HTMLButtonElement>('button[aria-checked="true"]');
      setThumb(b ? { x: b.offsetLeft, w: b.offsetWidth } : null);
    };
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [value, options.length]);
  return (
    <div
      className={`segmented ${thumb ? "has-thumb" : ""}`}
      role="radiogroup"
      aria-label={label}
      ref={root}
      onKeyDown={(e) => {
        // Radio-group keyboard pattern: arrows move and select; one tab stop for the group.
        const step = e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 0;
        if (!step || options.length === 0) return;
        e.preventDefault();
        const i = Math.max(0, options.findIndex((o) => o.value === value));
        const next = options[(i + step + options.length) % options.length];
        if (!next) return;
        onChange(next.value);
        requestAnimationFrame(() => root.current?.querySelector<HTMLButtonElement>('button[aria-checked="true"]')?.focus());
      }}
    >
      {thumb && <span className="segmented-thumb" style={{ transform: `translateX(${thumb.x}px)`, width: thumb.w }} aria-hidden />}
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          role="radio"
          aria-checked={value === o.value}
          tabIndex={value === o.value || !options.some((x) => x.value === value) ? 0 : -1}
          onClick={() => onChange(o.value)}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}

/** Evidence level 0-5 as pips plus a text label (colour is never the only signal). */
export function LevelPips({ level, label }: { level: number; label?: string }) {
  return (
    <span className="row" title={label}>
      <span className="level-pips" aria-hidden>
        {[1, 2, 3, 4, 5].map((n) => (
          <i
            key={n}
            className={n <= level ? "on" : ""}
            style={
              n <= level
                ? { background: `var(--lvl-${Math.max(level, 1)})` }
                : undefined
            }
          />
        ))}
      </span>
      {label && <span className="small muted">{label}</span>}
    </span>
  );
}

export function EmptyState({
  title,
  children,
  action,
}: {
  title: string;
  children?: ReactNode;
  action?: ReactNode;
}) {
  return (
    <div className="empty">
      <h3>{title}</h3>
      {children && <p style={{ maxWidth: 420 }}>{children}</p>}
      {action && <div style={{ marginTop: 8 }}>{action}</div>}
    </div>
  );
}

export function ErrorState({
  error,
  onRetry,
}: {
  error: Error;
  onRetry?: () => void;
}) {
  return (
    <div className="empty" role="alert">
      <h3>Couldn't load this</h3>
      <p className="error-text">{error.message}</p>
      {onRetry && <Button onClick={onRetry}>Try again</Button>}
    </div>
  );
}

export function Skeleton({
  height = 16,
  width = "100%",
}: {
  height?: number;
  width?: number | string;
}) {
  return <div className="skeleton" style={{ height, width }} aria-hidden />;
}

export function PageSkeleton() {
  return (
    <div className="stack" aria-busy="true" aria-label="Loading">
      <Skeleton height={30} width={260} />
      <Skeleton height={18} width={360} />
      <div style={{ height: 16 }} />
      <Skeleton height={120} />
      <Skeleton height={220} />
    </div>
  );
}

/** Keeps a removed toast mounted for one exit animation. */
function useLeavingToasts(toasts: ToastMsg[]) {
  const [shown, setShown] =
    useState<(ToastMsg & { leaving?: boolean })[]>(toasts);
  useEffect(() => {
    const reduce = window.matchMedia?.(
      "(prefers-reduced-motion: reduce)",
    ).matches;
    setShown((prev) => {
      const live = new Set(toasts.map((t) => t.id));
      const gone = prev
        .filter((t) => !live.has(t.id))
        .map((t) => ({ ...t, leaving: true }));
      const merged = [
        ...prev.filter((t) => live.has(t.id)),
        ...toasts.filter((t) => !prev.some((p) => p.id === t.id)),
      ];
      return reduce ? merged : [...gone, ...merged];
    });
  }, [toasts]);
  useEffect(() => {
    if (!shown.some((t) => t.leaving)) return;
    const id = setTimeout(
      () => setShown((p) => p.filter((t) => !t.leaving)),
      120,
    );
    return () => clearTimeout(id);
  }, [shown]);
  return shown;
}

export function Toasts() {
  const toasts = useLeavingToasts(useToasts());
  return (
    <div className="toasts" role="status" aria-live="polite">
      {toasts.map((t) => (
        <div
          key={t.id}
          className={`toast ${t.kind === "error" ? "toast-error" : ""} ${t.leaving ? "is-leaving" : ""}`}
        >
          {t.text}
        </div>
      ))}
    </div>
  );
}

export interface MenuItem {
  label: string;
  onSelect: () => void;
  danger?: boolean;
  separatorBefore?: boolean;
}

/** "⋯" button with a small popover menu (Esc / outside click closes). */
export function MoreMenu({
  items,
  label = "More actions",
}: {
  items: MenuItem[];
  label?: string;
}) {
  const [open, setOpen] = useState(false);
  const [up, setUp] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  // Open upward when the menu would run under the docked focus bar or the window edge (audit 2026-12-09).
  useLayoutEffect(() => {
    if (!open) {
      setUp(false);
      return;
    }
    const m = menuRef.current?.getBoundingClientRect();
    const bar = document.querySelector(".focusbar")?.getBoundingClientRect();
    const floor = bar && !ref.current?.closest(".focusbar") ? bar.top : window.innerHeight;
    if (m && m.bottom > floor - 8) setUp(true);
  }, [open]);
  useEffect(() => {
    if (!open) return;
    const trigger = () => ref.current?.querySelector<HTMLButtonElement>('button[aria-haspopup="menu"]');
    const close = (e: MouseEvent | KeyboardEvent) => {
      if (!(e instanceof KeyboardEvent)) {
        if (!ref.current?.contains(e.target as Node)) setOpen(false);
        return;
      }
      // Menu keyboard pattern (review 2026-12-08): arrows move, Esc/Tab close, focus returns to the trigger.
      const items = [...(ref.current?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]') ?? [])];
      const at = items.indexOf(document.activeElement as HTMLButtonElement);
      if (e.key === "Escape") {
        setOpen(false);
        trigger()?.focus();
      } else if (e.key === "Tab") {
        setOpen(false);
      } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        const next = items[(at + (e.key === "ArrowDown" ? 1 : -1) + items.length) % items.length];
        next?.focus();
      } else if (e.key === "Home" || e.key === "End") {
        e.preventDefault();
        (e.key === "Home" ? items[0] : items[items.length - 1])?.focus();
      }
    };
    document.addEventListener("mousedown", close);
    document.addEventListener("keydown", close);
    ref.current?.querySelector<HTMLButtonElement>(".menu button")?.focus();
    return () => {
      document.removeEventListener("mousedown", close);
      document.removeEventListener("keydown", close);
    };
  }, [open]);
  return (
    <div ref={ref} style={{ position: "relative" }}>
      <Button
        variant="ghost"
        size="sm"
        icon="more"
        aria-label={label}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
      />
      {open && (
        <div ref={menuRef} className="menu" role="menu" style={up ? { right: 0, bottom: 34 } : { right: 0, top: 30 }}>
          {items.map((it) => (
            <div key={it.label}>
              {it.separatorBefore && <hr />}
              <button
                role="menuitem"
                type="button"
                style={it.danger ? { color: "var(--danger)" } : undefined}
                onClick={() => {
                  setOpen(false);
                  // Focus back on the trigger first, so a dialog opened by the item returns focus there.
                  ref.current?.querySelector<HTMLButtonElement>('button[aria-haspopup="menu"]')?.focus();
                  it.onSelect();
                }}
              >
                {it.label}
              </button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

export function StatLine({
  label,
  value,
  hint,
}: {
  label: string;
  value: ReactNode;
  hint?: ReactNode;
}) {
  return (
    <div className="stack-sm" style={{ gap: 2 }}>
      <span
        className="xs faint"
        style={{
          textTransform: "uppercase",
          letterSpacing: "0.04em",
          fontWeight: 600,
        }}
      >
        {label}
      </span>
      <span
        className="num"
        style={{ fontSize: "var(--text-xl)", fontWeight: 600 }}
      >
        {value}
      </span>
      {hint && <span className="xs muted">{hint}</span>}
    </div>
  );
}

export { Icon };
