/** The buddy's spaceship, drawn in two layers so he can sit between the hull and the glass dome. */
export function ShipHull() {
  return (
    <svg viewBox="0 0 150 92" width="150" height="92" className="block overflow-visible" aria-hidden>
      <defs>
        <linearGradient id="sh-body" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#f3f1ff" />
          <stop offset="0.45" stopColor="#b9b3e6" />
          <stop offset="1" stopColor="#5b5390" />
        </linearGradient>
        <linearGradient id="sh-brand" x1="0" y1="0" x2="1" y2="0">
          <stop offset="0" stopColor="#ff5fc6" />
          <stop offset="0.5" stopColor="#9b7cff" />
          <stop offset="1" stopColor="#45e3f2" />
        </linearGradient>
        <radialGradient id="sh-cabin" cx="0.5" cy="0.6" r="0.6">
          <stop offset="0" stopColor="#3a2f86" />
          <stop offset="1" stopColor="#120c33" />
        </radialGradient>
        <linearGradient id="sh-flame" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#ffffff" />
          <stop offset="0.35" stopColor="#7de9ff" />
          <stop offset="1" stopColor="#9b7cff" stopOpacity="0" />
        </linearGradient>
      </defs>
      <g className="ship-flame">
        <path d="M63 68 Q75 66 87 68 Q82 84 75 92 Q68 84 63 68 Z" fill="url(#sh-flame)" />
      </g>
      <ellipse cx="75" cy="52" rx="29" ry="21" fill="url(#sh-cabin)" />
      <path d="M8 62 Q75 40 142 62 Q146 70 134 72 Q75 78 16 72 Q4 70 8 62 Z" fill="url(#sh-body)" />
      <path d="M12 66 Q75 48 138 66" stroke="url(#sh-brand)" strokeWidth="3.2" fill="none" strokeLinecap="round" />
      <path d="M20 59 Q50 50 75 49" stroke="#ffffff" strokeOpacity="0.7" strokeWidth="2.2" fill="none" strokeLinecap="round" />
      <path d="M58 72 H92 L86 79 H64 Z" fill="#4a4380" />
      <g>
        <circle className="ship-light" cx="34" cy="68" r="2.6" fill="#45e3f2" />
        <circle className="ship-light" cx="75" cy="73.5" r="2.6" fill="#ff5fc6" />
        <circle className="ship-light" cx="116" cy="68" r="2.6" fill="#ffd45e" />
      </g>
    </svg>
  );
}

export function ShipGlass() {
  return (
    <svg viewBox="0 0 150 92" width="150" height="92" className="block overflow-visible" aria-hidden>
      <defs>
        <linearGradient id="sh-glass" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#ffffff" stopOpacity="0.5" />
          <stop offset="0.5" stopColor="#9fe8ff" stopOpacity="0.14" />
          <stop offset="1" stopColor="#ffffff" stopOpacity="0.28" />
        </linearGradient>
      </defs>
      <path d="M44 60 C42 22 108 22 106 60 Q75 52 44 60 Z" fill="url(#sh-glass)" stroke="#ffffff" strokeOpacity="0.55" strokeWidth="1.6" />
      <path d="M54 44 Q58 32 72 29" stroke="#ffffff" strokeOpacity="0.8" strokeWidth="2.4" fill="none" strokeLinecap="round" />
    </svg>
  );
}
