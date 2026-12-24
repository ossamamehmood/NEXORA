import type { Ref } from 'react';

export type BuddyState = 'idle' | 'wave' | 'scan' | 'clean' | 'cheer' | 'game' | 'run' | 'press' | 'sleep';

/**
 * Nex, the widget's assistant. Pure SVG with gradients for the toy-like 3D look and
 * CSS transforms for the motion: no canvas, no 3D engine, no images, so it costs next
 * to nothing. All motion pauses when the widget isn't visible.
 */
export function Buddy({ state, paused, onClick, svgRef }: { state: BuddyState; paused: boolean; onClick: () => void; svgRef?: Ref<SVGSVGElement> }) {
  return (
    <svg
      ref={svgRef}
      viewBox="0 0 180 132"
      width="180"
      height="132"
      className={`bd${paused ? ' bd-paused' : ''}`}
      data-s={state}
      onClick={onClick}
      role="button"
      aria-label="Nex, your assistant. Click for a tip."
    >
      <defs>
        <linearGradient id="bd-brand" x1="0" y1="0" x2="1" y2="0">
          <stop offset="0" stopColor="#ff5fc6" />
          <stop offset="0.52" stopColor="#9b7cff" />
          <stop offset="1" stopColor="#45e3f2" />
        </linearGradient>
        <radialGradient id="bd-skin" cx="0.38" cy="0.3" r="0.8">
          <stop offset="0" stopColor="#fff3f6" />
          <stop offset="0.6" stopColor="#ffd9e3" />
          <stop offset="1" stopColor="#f0aebf" />
        </radialGradient>
        <linearGradient id="bd-hair" x1="0" y1="0" x2="0.4" y2="1">
          <stop offset="0" stopColor="#3a3258" />
          <stop offset="1" stopColor="#0a0716" />
        </linearGradient>
        <linearGradient id="bd-shirt" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#2b2447" />
          <stop offset="1" stopColor="#0d0920" />
        </linearGradient>
        <linearGradient id="bd-pants" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#4a3a8f" />
          <stop offset="1" stopColor="#201447" />
        </linearGradient>
        <radialGradient id="bd-orb" cx="0.35" cy="0.3" r="0.8">
          <stop offset="0" stopColor="#ff9ee0" />
          <stop offset="0.45" stopColor="#e64bd0" />
          <stop offset="1" stopColor="#6a1fb0" />
        </radialGradient>
        <radialGradient id="bd-iris" cx="0.4" cy="0.35" r="0.8">
          <stop offset="0" stopColor="#c9a8ff" />
          <stop offset="1" stopColor="#6d3bd6" />
        </radialGradient>
        <linearGradient id="bd-bristle" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#ff9ee0" />
          <stop offset="1" stopColor="#c44cff" />
        </linearGradient>
      </defs>

      <ellipse cx="90" cy="131" rx="30" ry="3.6" fill="#000" fillOpacity="0.28" />
      <g className="all">
        {/* legs dangle over the top edge of the panel */}
        <g className="legL">
          <rect x="70" y="98" width="18" height="28" rx="8" fill="url(#bd-pants)" />
          <ellipse cx="78" cy="127" rx="11" ry="5" fill="#f4f0ff" />
          <path d="M67 128 Q78 133 89 128" stroke="#45e3f2" strokeWidth="2.6" fill="none" strokeLinecap="round" />
        </g>
        <g className="legR">
          <rect x="92" y="98" width="18" height="28" rx="8" fill="url(#bd-pants)" />
          <ellipse cx="102" cy="127" rx="11" ry="5" fill="#f4f0ff" />
          <path d="M91 128 Q102 133 113 128" stroke="#ff5fc6" strokeWidth="2.6" fill="none" strokeLinecap="round" />
        </g>

        <g className="body">
          {/* hood behind the head */}
          <path d="M62 62 C58 44 70 30 90 30 C110 30 122 44 118 62 Z" fill="url(#bd-shirt)" />
          {/* torso */}
          <rect x="64" y="60" width="52" height="46" rx="16" fill="url(#bd-shirt)" />
          <path d="M70 66 Q90 60 110 66" stroke="#ffffff" strokeOpacity="0.10" strokeWidth="2" fill="none" strokeLinecap="round" />
          <path d="M72 70 L72 100 M108 70 L108 100" stroke="url(#bd-brand)" strokeWidth="1.6" strokeLinecap="round" strokeOpacity="0.85" />
          <circle className="pulse" cx="90" cy="86" r="12" fill="#ff5fc6" fillOpacity="0.22" />
          <circle cx="90" cy="86" r="8" fill="url(#bd-orb)" />
          <circle cx="90" cy="86" r="8" fill="none" stroke="#ffffff" strokeOpacity="0.35" strokeWidth="1" />
          <ellipse cx="87.5" cy="83.5" rx="2.6" ry="1.8" fill="#ffffff" fillOpacity="0.55" />

          {/* left arm (waves, cheers) */}
          <g className="armL">
            <rect x="62" y="66" width="12" height="24" rx="6" fill="url(#bd-shirt)" />
            <rect x="62" y="84" width="12" height="4" rx="2" fill="#45e3f2" />
            <circle cx="68" cy="92" r="5.6" fill="url(#bd-skin)" />
          </g>

          {/* right arm (holds the tools) */}
          <g className="armR">
            <g className="tool tool-scan">
              <line x1="112" y1="94" x2="112" y2="106" stroke="#d9d2f5" strokeWidth="3.2" strokeLinecap="round" />
              <circle cx="112" cy="116" r="9" fill="#45e3f2" fillOpacity="0.2" stroke="#45e3f2" strokeWidth="3" />
              <path d="M107 112 Q110 109 114 110" stroke="#ffffff" strokeOpacity="0.8" strokeWidth="1.6" fill="none" strokeLinecap="round" />
            </g>
            <g className="tool tool-clean">
              <line x1="112" y1="94" x2="112" y2="114" stroke="#d9d2f5" strokeWidth="3.2" strokeLinecap="round" />
              <path d="M103 114 H121 L125 128 H99 Z" fill="url(#bd-bristle)" />
              <path d="M106 118 V127 M112 118 V127 M118 118 V127" stroke="#ffffff" strokeOpacity="0.35" strokeWidth="1" />
            </g>
            <rect x="106" y="66" width="12" height="24" rx="6" fill="url(#bd-shirt)" />
            <rect x="106" y="84" width="12" height="4" rx="2" fill="#ff5fc6" />
            <circle cx="112" cy="92" r="5.6" fill="url(#bd-skin)" />
          </g>

          {/* head */}
          <g className="head">
            <circle cx="66" cy="42" r="4.6" fill="url(#bd-skin)" />
            <circle cx="114" cy="42" r="4.6" fill="url(#bd-skin)" />
            <circle cx="90" cy="40" r="25" fill="url(#bd-skin)" />
            <circle cx="75" cy="53" r="4" fill="#ff7aa8" fillOpacity="0.3" />
            <circle cx="105" cy="53" r="4" fill="#ff7aa8" fillOpacity="0.3" />
            {/* hair */}
            <path d="M64 40 C60 20 74 12 90 12 C106 12 120 20 116 40 C112 30 104 26 90 26 C76 26 68 30 64 40 Z" fill="url(#bd-hair)" />
            <polygon points="70,20 73,3 83,16" fill="url(#bd-hair)" />
            <polygon points="83,15 92,0 99,15" fill="url(#bd-hair)" />
            <polygon points="98,16 109,4 112,22" fill="url(#bd-hair)" />
            <path d="M76 20 Q84 14 92 18" stroke="#ffffff" strokeOpacity="0.16" strokeWidth="2" fill="none" strokeLinecap="round" />
            {/* infinity visor in the theme gradient */}
            <path className="glow" d="M90 43 C87 33 69 33 69 43 C69 53 87 53 90 43 C93 33 111 33 111 43 C111 53 93 53 90 43 Z" fill="none" stroke="#45e3f2" strokeWidth="9" strokeOpacity="0" />
            <path d="M90 43 C87 33 69 33 69 43 C69 53 87 53 90 43 C93 33 111 33 111 43 C111 53 93 53 90 43 Z" fill="#ffffff" fillOpacity="0.94" stroke="url(#bd-brand)" strokeWidth="4.6" strokeLinejoin="round" />
            <g className="blink">
              <g className="eyes">
              <circle cx="80" cy="43" r="5.2" fill="url(#bd-iris)" />
              <circle cx="100" cy="43" r="5.2" fill="url(#bd-iris)" />
              <circle cx="80" cy="43" r="2.3" fill="#1b0f3a" />
              <circle cx="100" cy="43" r="2.3" fill="#1b0f3a" />
              <circle cx="78.6" cy="41.4" r="1.2" fill="#ffffff" />
              <circle cx="98.6" cy="41.4" r="1.2" fill="#ffffff" />
              </g>
            </g>
            <path d="M89 49 Q90 51 91.5 49.5" stroke="#d9889c" strokeWidth="1.4" fill="none" strokeLinecap="round" />
            <path className="smile" d="M83 56 Q90 61 97 56" stroke="#c2506a" strokeWidth="2" fill="none" strokeLinecap="round" />
            <ellipse className="open" cx="90" cy="58" rx="4.2" ry="3.4" fill="#8a2040" />
            {/* headset, only while Game Mode starts */}
            <g className="headset">
              <path d="M65 40 C62 16 118 16 115 40" stroke="#1d1538" strokeWidth="4" fill="none" strokeLinecap="round" />
              <rect x="60" y="36" width="9" height="15" rx="4.5" fill="#45e3f2" />
              <rect x="111" y="36" width="9" height="15" rx="4.5" fill="#ff5fc6" />
            </g>
          </g>
        </g>

        <g className="zzs" fill="#b9a8ff" fontFamily="monospace" fontWeight="700">
          <text className="zz z1" x="116" y="24" fontSize="12">z</text>
          <text className="zz z2" x="124" y="14" fontSize="9">z</text>
        </g>

        {/* sparkles for cleaning and cheering */}
        <g className="sparks">
          <circle className="spark s1" cx="142" cy="96" r="2.6" fill="#45e3f2" />
          <circle className="spark s2" cx="152" cy="102" r="2" fill="#ff5fc6" />
          <circle className="spark s3" cx="134" cy="104" r="1.8" fill="#9b7cff" />
          <circle className="spark s4" cx="158" cy="92" r="1.8" fill="#ffffff" />
        </g>
      </g>
    </svg>
  );
}
