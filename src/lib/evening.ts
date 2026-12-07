// Per-day memory for the start-of-evening card (research 2026-12-07, R3). Browser storage only: it is a
// convenience, and the app works the same when storage is unavailable.

export const store = {
  get(key: string): string | null {
    try {
      return localStorage.getItem(key);
    } catch {
      return null;
    }
  },
  set(key: string, value: string) {
    try {
      localStorage.setItem(key, value);
    } catch {
      /* private mode: keep it for this render only */
    }
  },
};

export const eveningKey = (date: string) => `eveningStarted:${date}`;
export const obstacleKey = (date: string) => `eveningObstacle:${date}`;

/** True until the evening card was used or dismissed today. */
export function eveningPending(date: string): boolean {
  return store.get(eveningKey(date)) === null;
}
