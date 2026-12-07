// Plan steps can carry a fixed deadline as the first sentence of their notes: "Finish by Tue 8 Dec. ..."
// (the mid-February plan does). These helpers read it so screens can show it as a chip.

const MONTHS = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

/** Splits "Finish by Tue 8 Dec. Rest of the note" into the label and the remaining note. */
export function splitFinishBy(notes: string): { finishBy: string | null; rest: string } {
  const m = notes.match(/^\s*Finish by ([^.]+)\.\s*/i);
  if (!m || !m[1]) return { finishBy: null, rest: notes };
  return { finishBy: m[1].trim(), rest: notes.slice(m[0].length) };
}

/** "Tue 8 Dec" → "2026-12-08", choosing the year that puts the date closest to `today` (YYYY-MM-DD). */
export function finishByDate(label: string, today: string): string | null {
  const m = label.match(/(\d{1,2})\s+([A-Za-z]{3})/);
  if (!m || !m[1] || !m[2]) return null;
  const month = MONTHS.indexOf(m[2].toLowerCase());
  if (month < 0) return null;
  const day = Number(m[1]);
  const base = Number(today.slice(0, 4));
  const t = Date.parse(`${today}T00:00:00Z`);
  let best: string | null = null;
  let bestDiff = Infinity;
  for (const y of [base - 1, base, base + 1]) {
    const iso = `${y}-${String(month + 1).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
    const diff = Math.abs(Date.parse(`${iso}T00:00:00Z`) - t);
    if (diff < bestDiff) {
      bestDiff = diff;
      best = iso;
    }
  }
  return best;
}
