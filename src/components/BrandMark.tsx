/** The app's mark, same drawing as assets/icon.svg (rising bars + the day's spark), sized for the sidebar. */
export function BrandMark({ size = 24 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="100 100 824 824" aria-hidden className="brand-mark">
      <defs>
        <linearGradient id="bm-body" x1="0.15" y1="0" x2="0.85" y2="1">
          <stop offset="0" stopColor="#1FA595" />
          <stop offset="0.55" stopColor="#127A70" />
          <stop offset="1" stopColor="#0A524C" />
        </linearGradient>
        <linearGradient id="bm-spark" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#FFD27A" />
          <stop offset="1" stopColor="#F2A93B" />
        </linearGradient>
      </defs>
      <rect x="100" y="100" width="824" height="824" rx="186" fill="url(#bm-body)" />
      <g fill="#F6F2E8">
        <rect x="272" y="520" width="128" height="208" rx="40" opacity="0.6" />
        <rect x="448" y="424" width="128" height="304" rx="40" opacity="0.8" />
        <rect x="624" y="328" width="128" height="400" rx="40" />
      </g>
      <circle cx="806" cy="256" r="52" fill="url(#bm-spark)" />
    </svg>
  );
}
