import { useId } from 'react';

/** The NEXORA mark: a glossy aurora squircle with a light-drawn N and a care sparkle. */
export function BrandMark({ size = 28 }: { size?: number }) {
  const id = useId().replace(/:/g, '');
  return (
    <svg width={size} height={size} viewBox="0 0 512 512" aria-hidden>
      <defs>
        <linearGradient id={`b${id}`} x1="0" y1="1" x2="1" y2="0">
          <stop offset="0" stopColor="#170834" />
          <stop offset="0.55" stopColor="#3B158F" />
          <stop offset="1" stopColor="#6A26E0" />
        </linearGradient>
        <radialGradient id={`p${id}`} cx="0.18" cy="0.12" r="0.75">
          <stop offset="0" stopColor="#FF5FC6" stopOpacity="0.95" />
          <stop offset="0.6" stopColor="#FF5FC6" stopOpacity="0" />
        </radialGradient>
        <radialGradient id={`c${id}`} cx="0.92" cy="0.95" r="0.7">
          <stop offset="0" stopColor="#3BE6F7" stopOpacity="0.9" />
          <stop offset="0.65" stopColor="#3BE6F7" stopOpacity="0" />
        </radialGradient>
      </defs>
      <rect x="16" y="16" width="480" height="480" rx="118" fill={`url(#b${id})`} />
      <rect x="16" y="16" width="480" height="480" rx="118" fill={`url(#p${id})`} />
      <rect x="16" y="16" width="480" height="480" rx="118" fill={`url(#c${id})`} />
      <rect x="17.5" y="17.5" width="477" height="477" rx="116.5" fill="none" stroke="#fff" strokeOpacity="0.22" strokeWidth="3" />
      <path d="M168 352V172L344 352V172" fill="none" stroke="#fff" strokeWidth="58" strokeLinecap="round" strokeLinejoin="round" />
      <path d="M398 104 L408 132 L436 142 L408 152 L398 180 L388 152 L360 142 L388 132 Z" fill="#fff" />
    </svg>
  );
}
