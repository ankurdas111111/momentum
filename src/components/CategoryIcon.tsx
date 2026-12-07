import type { TaskCategory } from "../lib/types";
import { Icon, type IconName } from "./Icon";

const ICON: Record<TaskCategory, IconName> = {
  java: "java",
  dsa: "dsa",
  lld: "layers",
  spring: "spring",
  backend: "database",
  capstone: "capstone",
  interview: "chat",
  review: "refresh",
  other: "today",
};

/** A small tinted tile with the category's icon; colours come from `.cat-<category>` in features.css. */
export function CategoryIcon({ category, size = 32 }: { category: TaskCategory; size?: number }) {
  return (
    <span className={`cat-tile cat-${category}`} style={{ width: `${size / 16}rem`, height: `${size / 16}rem` }} aria-hidden>
      <Icon name={ICON[category]} size={Math.round(size * 0.5)} />
    </span>
  );
}

/** Drops the in-app pacing sentence, which is addressed to the user in the complete dialog anyway. */
export function cleanDescription(d: string): string {
  return d
    .replace(/\s*Go at your own pace:[^.]*\./g, "")
    .replace(/\s*Finish by [^.]+\.\s*/i, " ")
    .trim();
}

/** "Tue 8 Dec" when a plan step's description carries "Finish by Tue 8 Dec." (shown as a chip instead). */
export function finishByOf(d: string): string | null {
  return d.match(/Finish by ([^.]+)\./i)?.[1]?.trim() ?? null;
}
