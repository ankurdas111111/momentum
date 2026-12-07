import { describe, expect, it } from "vitest";
import { QUOTES, quoteFor } from "./quotes";

describe("quotes", () => {
  it("has at least 500 unique, positive lines", () => {
    expect(QUOTES.length).toBeGreaterThanOrEqual(500);
    expect(new Set(QUOTES.map((q) => q.text.toLowerCase())).size).toBe(QUOTES.length);
    const negative = QUOTES.filter((q) => /\b(fail|failure|never|quit|lazy|worst|lose|can't|don't|won't|afraid|fear)\b/i.test(q.text));
    expect(negative.map((q) => q.text)).toEqual([]);
  });

  it("keeps one quote per day and changes the next day", () => {
    expect(quoteFor("2026-12-07")).toEqual(quoteFor("2026-12-07"));
    expect(quoteFor("2026-12-07")).not.toEqual(quoteFor("2026-12-08"));
    expect(quoteFor("2026-12-07", 1)).toEqual(quoteFor("2026-12-08"));
  });
});
