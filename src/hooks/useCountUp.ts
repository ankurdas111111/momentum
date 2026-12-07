import { useEffect, useRef, useState } from "react";

const reduced = () => typeof window !== "undefined" && !!window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;

/** Animates a number from what is on screen (0 on first show) to `target`. Instant with Reduce Motion. */
export function useCountUp(target: number, ms = 700): number {
  const [shown, setShown] = useState(() => (reduced() ? target : 0));
  const current = useRef(shown);
  useEffect(() => {
    const a = current.current;
    if (reduced() || a === target) {
      current.current = target;
      setShown(target);
      return;
    }
    const start = performance.now();
    let raf = 0;
    const tick = (now: number) => {
      const t = Math.min(1, (now - start) / ms);
      const v = Math.round(a + (target - a) * (1 - Math.pow(1 - t, 3)));
      current.current = v;
      setShown(v);
      if (t < 1) raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    // An interrupted count resumes from the number on screen, so it never jumps.
    return () => cancelAnimationFrame(raf);
  }, [target, ms]);
  return shown;
}
