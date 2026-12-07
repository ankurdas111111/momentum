import {
  useCallback,
  useEffect,
  useRef,
  useId,
  useState,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";
import { Button } from "./Button";

/** Open modals, innermost last: only the top one reacts to Esc / Tab. */
const modalStack: object[] = [];

/** Esc closes, focus moves into the panel and returns to the opener on close, Tab stays inside.
 *  Runs once per mount: `onClose` is read through a ref, so inline callbacks don't refocus. */
function useModal(onClose: () => void) {
  const ref = useRef<HTMLDivElement>(null);
  const closeRef = useRef(onClose);
  closeRef.current = onClose;
  useEffect(() => {
    const token = {};
    modalStack.push(token);
    const opener = document.activeElement as HTMLElement | null;
    const panel = ref.current;
    // A marked field wins over document order (a drawer's Close button comes first in the DOM).
    const first =
      panel?.querySelector<HTMLElement>("[data-autofocus]") ??
      panel?.querySelector<HTMLElement>("input, textarea, select, button");
    first?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (modalStack[modalStack.length - 1] !== token) return;
      if (e.key === "Escape") {
        e.stopPropagation();
        closeRef.current();
      }
      if (e.key === "Tab" && panel) {
        const items = [
          ...panel.querySelectorAll<HTMLElement>(
            "button, input, textarea, select, a[href], [tabindex='0']",
          ),
        ].filter((el) => !el.hasAttribute("disabled"));
        const [a, z] = [items[0], items[items.length - 1]];
        if (!a || !z) return;
        if (e.shiftKey && document.activeElement === a) {
          e.preventDefault();
          z.focus();
        } else if (!e.shiftKey && document.activeElement === z) {
          e.preventDefault();
          a.focus();
        }
      }
    };
    document.addEventListener("keydown", onKey, true);
    return () => {
      document.removeEventListener("keydown", onKey, true);
      modalStack.splice(modalStack.indexOf(token), 1);
      opener?.focus?.();
    };
  }, []);
  return ref;
}

const EXIT_MS = 120;

/** Delays the parent's onClose by one exit animation; repeat calls are ignored (Esc, scrim, buttons share it). */
function useClosing(onClose: () => void) {
  const [closing, setClosing] = useState(false);
  const closedRef = useRef(false);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const closeRef = useRef(onClose);
  closeRef.current = onClose;
  useEffect(() => () => clearTimeout(timer.current), []);
  const close = useCallback(() => {
    if (closedRef.current) return;
    closedRef.current = true;
    if (window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) {
      closeRef.current();
      return;
    }
    setClosing(true);
    timer.current = setTimeout(() => closeRef.current(), EXIT_MS);
  }, []);
  return { closing, close };
}

export function Dialog({
  title,
  description,
  children,
  footer,
  onClose,
  wide,
}: {
  title: string;
  description?: ReactNode;
  children?: ReactNode;
  footer?: ReactNode | ((close: () => void) => ReactNode);
  onClose: () => void;
  wide?: boolean;
}) {
  const { closing, close } = useClosing(onClose);
  const ref = useModal(close);
  const titleId = useId(); // unique per dialog, so stacked dialogs announce their own title
  return createPortal(
    <>
      <div
        className={`overlay ${closing ? "is-closing" : ""}`}
        onClick={close}
      />
      <div
        ref={ref}
        className={`dialog ${wide ? "dialog-wide" : ""} ${closing ? "is-closing" : ""}`}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
      >
        <div className="dialog-head">
          <h2 id={titleId} style={{ fontSize: "var(--text-lg)" }}>
            {title}
          </h2>
          {description && (
            <p className="muted small" style={{ marginTop: 4 }}>
              {description}
            </p>
          )}
        </div>
        <div className="dialog-body">{children}</div>
        {footer && (
          <div className="dialog-foot">
            {typeof footer === "function" ? footer(close) : footer}
          </div>
        )}
      </div>
    </>,
    document.body,
  );
}

export function Drawer({
  title,
  subtitle,
  children,
  footer,
  onClose,
}: {
  title: ReactNode;
  subtitle?: ReactNode;
  children: ReactNode;
  footer?: ReactNode | ((close: () => void) => ReactNode);
  onClose: () => void;
}) {
  const { closing, close } = useClosing(onClose);
  const ref = useModal(close);
  const titleId = useId(); // unique per dialog, so stacked dialogs announce their own title
  return createPortal(
    <>
      <div
        className={`overlay ${closing ? "is-closing" : ""}`}
        onClick={close}
      />
      <aside
        ref={ref}
        className={`drawer ${closing ? "is-closing" : ""}`}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
      >
        <div className="drawer-head">
          <div className="grow">
            <h2 id={titleId} style={{ fontSize: "var(--text-xl)" }}>
              {title}
            </h2>
            {subtitle && (
              <div className="muted small" style={{ marginTop: 4 }}>
                {subtitle}
              </div>
            )}
          </div>
          <Button variant="ghost" icon="x" aria-label="Close" onClick={close} />
        </div>
        <div className="drawer-body">{children}</div>
        {footer && (
          <div className="drawer-foot">
            {typeof footer === "function" ? footer(close) : footer}
          </div>
        )}
      </aside>
    </>,
    document.body,
  );
}

export function Confirm({
  title,
  body,
  confirmLabel,
  danger,
  onConfirm,
  onClose,
}: {
  title: string;
  body: ReactNode;
  confirmLabel: string;
  danger?: boolean;
  onConfirm: () => void | Promise<unknown>;
  onClose: () => void;
}) {
  const [busy, setBusy] = useState(false);
  return (
    <Dialog
      title={title}
      onClose={onClose}
      footer={(close) => (
        <>
          <Button onClick={close}>Cancel</Button>
          <Button
            variant={danger ? "danger" : "primary"}
            disabled={busy}
            onClick={async () => {
              setBusy(true);
              await onConfirm();
              setBusy(false);
              close();
            }}
          >
            {confirmLabel}
          </Button>
        </>
      )}
    >
      <div className="muted">{body}</div>
    </Dialog>
  );
}
