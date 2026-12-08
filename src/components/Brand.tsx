export function BrandMark({ size = 28 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 32 32" aria-hidden>
      <defs>
        <linearGradient id="nx-g" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#02FEDC" />
          <stop offset="0.52" stopColor="#5A5CFF" />
          <stop offset="1" stopColor="#F502FD" />
        </linearGradient>
      </defs>
      <rect x="1" y="1" width="30" height="30" rx="8" className="fill-surface" stroke="url(#nx-g)" strokeWidth="1.5" />
      <path d="M10 22V10l12 12V10" fill="none" stroke="url(#nx-g)" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}
