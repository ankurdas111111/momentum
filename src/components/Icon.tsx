// Stroke icons drawn for Momentum (24px grid, 1.6 stroke). Decorative unless `label` is given.
const PATHS: Record<string, string> = {
  today: "M4 7h16M4 12h16M4 17h10",
  roadmap: "M5 19V5m0 0 4 3 5-3 5 3v11l-5-3-5 3-4-3",
  dsa: "M8 9l-4 3 4 3M16 9l4 3-4 3M14 5l-4 14",
  java: "M7 3h10v4a5 5 0 0 1-10 0V3zM5 21h14M9 17h6",
  spring: "M12 21c-5 0-8-3.5-8-8 0-5 5-8 14-9-1 9-4 17-6 17zM8 17c2-3 5-6 9-8",
  capstone: "M3 7l9-4 9 4-9 4-9-4zm0 5l9 4 9-4M3 17l9 4 9-4",
  analytics: "M4 20V10m6 10V4m6 16v-7m6 7H2",
  settings: "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zm7.4-3a7.4 7.4 0 0 0-.1-1.3l2-1.6-2-3.4-2.4 1a7.6 7.6 0 0 0-2.2-1.3L14.4 3h-4l-.4 2.4a7.6 7.6 0 0 0-2.2 1.3l-2.4-1-2 3.4 2 1.6a7.4 7.4 0 0 0 0 2.6l-2 1.6 2 3.4 2.4-1a7.6 7.6 0 0 0 2.2 1.3l.4 2.4h4l.4-2.4a7.6 7.6 0 0 0 2.2-1.3l2.4 1 2-3.4-2-1.6c.1-.4.1-.9.1-1.3z",
  play: "M8 5v14l11-7z",
  pause: "M8 5v14M16 5v14",
  stop: "M6 6h12v12H6z",
  check: "M5 12.5l4.5 4.5L19 7.5",
  x: "M6 6l12 12M18 6L6 18",
  plus: "M12 5v14M5 12h14",
  more: "M5 12h.01M12 12h.01M19 12h.01",
  chevronRight: "M9 6l6 6-6 6",
  chevronDown: "M6 9l6 6 6-6",
  arrowRight: "M5 12h14m-5-5 5 5-5 5",
  clock: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zm0-13v4l3 2",
  sun: "M12 17a5 5 0 1 0 0-10 5 5 0 0 0 0 10zM12 1v2M12 21v2M4.2 4.2l1.4 1.4M18.4 18.4l1.4 1.4M1 12h2M21 12h2M4.2 19.8l1.4-1.4M18.4 5.6l1.4-1.4",
  moon: "M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z",
  cloud: "M7 18h10a4 4 0 0 0 .5-8A6 6 0 0 0 6 9.5 4.3 4.3 0 0 0 7 18z",
  cloudOff: "M3 3l18 18M9.3 6.4A6 6 0 0 1 17.5 10a4 4 0 0 1 2.7 6.6M17 18H7a4.3 4.3 0 0 1-1.2-8.4",
  link: "M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1",
  refresh: "M20 11a8 8 0 0 0-14.9-3M4 4v4h4M4 13a8 8 0 0 0 14.9 3M20 20v-4h-4",
  bell: "M6 16V11a6 6 0 1 1 12 0v5l2 2H4l2-2zM10 21h4",
  award: "M12 15a6 6 0 1 0 0-12 6 6 0 0 0 0 12zM8.5 14 7 22l5-3 5 3-1.5-8",
  search: "M11 19a8 8 0 1 0 0-16 8 8 0 0 0 0 16zm10 2-4.3-4.3",
  lock: "M6 11h12v10H6zM8 11V7a4 4 0 0 1 8 0v4",
  edit: "M4 20h4L19 9l-4-4L4 16v4zM13.5 6.5l4 4",
  trash: "M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3",
  calendar: "M4 6h16v15H4zM4 10h16M8 3v4M16 3v4",
  back: "M15 6l-6 6 6 6",
  copy: "M9 9h11v11H9zM5 15H4V4h11v1",
  database: "M12 3c4.4 0 8 1.3 8 3s-3.6 3-8 3-8-1.3-8-3 3.6-3 8-3zM4 6v6c0 1.7 3.6 3 8 3s8-1.3 8-3V6M4 12v6c0 1.7 3.6 3 8 3s8-1.3 8-3v-6",
  layers: "M12 3l9 5-9 5-9-5 9-5zM3 13l9 5 9-5",
  chat: "M4 5h16v11H9l-5 4V5zM8 10h8M8 13h5",
  target: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zm0-4a5 5 0 1 0 0-10 5 5 0 0 0 0 10zm0-4a1 1 0 1 0 0-2 1 1 0 0 0 0 2z",
};

export type IconName = keyof typeof PATHS | "flame";

export function Icon({ name, size = 16, label, className }: { name: IconName; size?: number; label?: string; className?: string }) {
  // In rem so icons grow with the fluid text size (16px = 1rem at a 1280px-wide window).
  const dim = `${size / 16}rem`;
  const a11y = label ? { role: "img", "aria-label": label } : { "aria-hidden": true };
  if (name === "more") {
    return (
      <svg width={dim} height={dim} viewBox="0 0 24 24" fill="currentColor" className={className} {...a11y}>
        <circle cx="5" cy="12" r="1.8" />
        <circle cx="12" cy="12" r="1.8" />
        <circle cx="19" cy="12" r="1.8" />
      </svg>
    );
  }
  if (name === "flame") {
    return (
      <svg width={dim} height={dim} viewBox="0 0 24 24" className={className} {...a11y}>
        <path
          d="M12 22c4.4 0 7-2.9 7-6.6 0-3.1-1.9-5.4-3.6-7.2-.3 1.6-1.1 2.8-2.3 3.3.4-3.4-1.2-6.6-4.1-8.5.2 2.8-1.1 4.6-2.6 6.4C4.9 11.3 5 12.8 5 15.4 5 19.1 7.6 22 12 22z"
          fill="var(--gold)"
        />
        <path d="M12 21c1.9 0 3-1.3 3-3 0-1.5-.9-2.6-1.8-3.4-.3 1-1 1.6-1.8 1.7.1-1.6-.6-3-1.7-3.9-.1 1.9-1.7 3-1.7 5.4 0 1.9 1.4 3.2 4 3.2z" fill="#f3d79b" />
      </svg>
    );
  }
  return (
    <svg
      width={dim}
      height={dim}
      viewBox="0 0 24 24"
      fill={name === "play" ? "currentColor" : "none"}
      stroke="currentColor"
      strokeWidth={1.6}
      strokeLinecap="round"
      strokeLinejoin="round"
      className={className}
      {...a11y}
    >
      <path d={PATHS[name]} />
    </svg>
  );
}
