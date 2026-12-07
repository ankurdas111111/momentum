import { useId } from "react";

export type MascotMood = "low" | "normal" | "high";

/** Momentum's mascot (owner request 2026-12-08): a round teal study buddy with a sprout that grows with you.
 *  Low day: a fist pump. Normal day: both arms up. High day: a crown and big jumps. Drawn inline (no assets);
 *  motion lives in features.css (.mascot-*) and stops under reduced motion. */
export function Mascot({ mood, size = 64, celebrate = false }: { mood: MascotMood; size?: number; celebrate?: boolean }) {
  const happy = mood !== "low";
  const uid = useId().replace(/:/g, "");
  const body = `mb-${uid}`;
  const gloss = `mg-${uid}`;
  const crown = `mc-${uid}`;
  return (
    <svg
      className={`mascot is-${mood} ${celebrate ? "is-celebrating" : ""}`}
      width={size}
      height={size * 1.1}
      viewBox="0 0 120 132"
      aria-hidden
    >
      <defs>
        <linearGradient id={body} x1="0" y1="0" x2="0.35" y2="1">
          <stop offset="0" stopColor="#4fe0d2" />
          <stop offset="0.55" stopColor="#22b8b0" />
          <stop offset="1" stopColor="#168f96" />
        </linearGradient>
        <radialGradient id={gloss} cx="0.35" cy="0.25" r="0.6">
          <stop offset="0" stopColor="#fff" stopOpacity="0.75" />
          <stop offset="1" stopColor="#fff" stopOpacity="0" />
        </radialGradient>
        <linearGradient id={crown} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#ffe066" />
          <stop offset="1" stopColor="#f59e0b" />
        </linearGradient>
      </defs>
      <ellipse className="mascot-shadow" cx="60" cy="125" rx="24" ry="4.5" />
      <g className="mascot-jump">
        <g className="mascot-legs">
          <rect x="44" y="104" width="11" height="16" rx="5.5" />
          <rect x="65" y="104" width="11" height="16" rx="5.5" />
        </g>
        {happy ? (
          <g className="mascot-arm is-left">
            <path d="M34 78 L17 60" />
            <circle cx="17" cy="60" r="6" />
          </g>
        ) : (
          <g className="mascot-arm is-down">
            <path d="M34 84 L24 98" />
            <circle cx="24" cy="98" r="6" />
          </g>
        )}
        <g className="mascot-arm is-right">
          <path d="M86 78 L103 60" />
          <circle cx="103" cy="60" r="6.5" />
        </g>
        <rect className="mascot-body" x="28" y="42" width="64" height="70" rx="31" fill={`url(#${body})`} />
        <ellipse cx="48" cy="58" rx="16" ry="12" fill={`url(#${gloss})`} />
        <ellipse className="mascot-belly" cx="60" cy="90" rx="20" ry="15" />
        {mood === "high" ? (
          <g className="mascot-crown">
            <path d="M42 46 L45 25 L54 36 L60 20 L66 36 L75 25 L78 46 Z" fill={`url(#${crown})`} />
            <circle className="gem-a" cx="60" cy="38" r="3.2" />
            <circle className="gem-b" cx="48" cy="40" r="2.4" />
            <circle className="gem-c" cx="72" cy="40" r="2.4" />
          </g>
        ) : (
          <g className="mascot-sprout">
            <path className="mascot-stem" d="M60 43 C60 37 60 33 60 29" />
            <path d="M60 32 C53 23 44 24 41 28 C46 35 55 36 60 32 Z" />
            <path d="M60 30 C66 20 76 19 79 23 C75 31 66 33 60 30 Z" />
            {mood === "normal" && <path className="mascot-star" d="M88 30 l2.4 5 5.4.6 -4 3.7 1.1 5.3 -4.9-2.7 -4.9 2.7 1.1-5.3 -4-3.7 5.4-.6 Z" />}
          </g>
        )}
        <g className="mascot-eyes">
          <ellipse cx="49" cy="68" rx="4.6" ry="6" />
          <ellipse cx="71" cy="68" rx="4.6" ry="6" />
          <circle className="mascot-glint" cx="50.6" cy="65.6" r="1.6" />
          <circle className="mascot-glint" cx="72.6" cy="65.6" r="1.6" />
        </g>
        <ellipse className="mascot-cheek" cx="40" cy="80" rx="5" ry="3" />
        <ellipse className="mascot-cheek" cx="80" cy="80" rx="5" ry="3" />
        {happy ? (
          <g className="mascot-mouth">
            <path d="M50 79 Q60 95 70 79 Z" />
            <path className="mascot-tongue" d="M55 86.5 Q60 92 65 86.5 Q60 84.5 55 86.5 Z" />
          </g>
        ) : (
          <path className="mascot-smile" d="M51 81 Q60 89 69 81" />
        )}
      </g>
    </svg>
  );
}
