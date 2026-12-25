import type { Ref } from 'react';

export type BuddyState = 'idle' | 'wave' | 'scan' | 'clean' | 'cheer' | 'game' | 'run' | 'press' | 'sleep' | 'walk' | 'dizzy' | 'fly';
export type BuddyKind = 'nex' | 'mira';

/**
 * Nex, the widget's assistant: a chibi hooded buddy with cat ears, an infinity visor in
 * the theme gradient and a glowing antenna. Pure SVG with gradients for the toy-like
 * look, moved with CSS transforms only (no canvas, no 3D engine, no images).
 */
export function Buddy({ state, paused, onClick, svgRef, kind = 'nex' }: { state: BuddyState; paused: boolean; onClick: () => void; svgRef?: Ref<SVGSVGElement>; kind?: BuddyKind }) {
  const mira = kind === 'mira';
  const name = mira ? 'Mira' : 'Nex';
  return (
    <svg
      ref={svgRef}
      viewBox="0 0 180 132"
      width="144"
      height="106"
      className={`bd${paused ? ' bd-paused' : ''}`}
      data-s={state}
      onClick={onClick}
      role="button"
      aria-label={`${name}, your desktop buddy. Click for a tip.`}
    >
      <defs>
        <linearGradient id="bd-brand" x1="0" y1="0" x2="1" y2="0">
          <stop offset="0" stopColor="#ff5fc6" />
          <stop offset="0.52" stopColor="#9b7cff" />
          <stop offset="1" stopColor="#45e3f2" />
        </linearGradient>
        <radialGradient id="bd-skin" cx="0.38" cy="0.3" r="0.85">
          <stop offset="0" stopColor="#fff6f8" />
          <stop offset="0.6" stopColor="#ffdde6" />
          <stop offset="1" stopColor="#f2b3c4" />
        </radialGradient>
        <linearGradient id="bd-hair" x1="0" y1="0" x2="0.4" y2="1">
          <stop offset="0" stopColor="#4a3f78" />
          <stop offset="1" stopColor="#120c28" />
        </linearGradient>
        <linearGradient id="bd-hair2" x1="0" y1="0" x2="0.4" y2="1">
          <stop offset="0" stopColor="#ff8fd8" />
          <stop offset="0.55" stopColor="#b25cf0" />
          <stop offset="1" stopColor="#4b2a9c" />
        </linearGradient>
        <linearGradient id="bd-shirt" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#38306a" />
          <stop offset="1" stopColor="#140d30" />
        </linearGradient>
        <linearGradient id="bd-pants" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#5a48a8" />
          <stop offset="1" stopColor="#261a55" />
        </linearGradient>
        <radialGradient id="bd-orb" cx="0.35" cy="0.3" r="0.8">
          <stop offset="0" stopColor="#ffb3ea" />
          <stop offset="0.45" stopColor="#e64bd0" />
          <stop offset="1" stopColor="#6a1fb0" />
        </radialGradient>
        <radialGradient id="bd-iris" cx="0.4" cy="0.35" r="0.85">
          <stop offset="0" stopColor="#d6bcff" />
          <stop offset="1" stopColor="#6d3bd6" />
        </radialGradient>
        <linearGradient id="bd-bristle" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#ff9ee0" />
          <stop offset="1" stopColor="#c44cff" />
        </linearGradient>
      </defs>

      <ellipse cx="90" cy="131" rx="30" ry="3.6" fill="#000" fillOpacity="0.28" />
      <g className="all">
        {/* chubby legs dangle over the top edge of the panel */}
        <g className="legL">
          <rect x="69" y="98" width="20" height="24" rx="9" fill="url(#bd-pants)" />
          <ellipse cx="78" cy="125" rx="12.5" ry="6" fill="#f6f2ff" />
          <path d="M67 126 Q78 133 89 126" stroke="#45e3f2" strokeWidth="2.8" fill="none" strokeLinecap="round" />
        </g>
        <g className="legR">
          <rect x="91" y="98" width="20" height="24" rx="9" fill="url(#bd-pants)" />
          <ellipse cx="102" cy="125" rx="12.5" ry="6" fill="#f6f2ff" />
          <path d="M91 126 Q102 133 113 126" stroke="#ff5fc6" strokeWidth="2.8" fill="none" strokeLinecap="round" />
        </g>

        <g className="body">
          {/* torso */}
          <rect x="66" y="64" width="48" height="42" rx="16" fill="url(#bd-shirt)" />
          <path d="M72 72 L72 100 M108 72 L108 100" stroke="url(#bd-brand)" strokeWidth="1.6" strokeLinecap="round" strokeOpacity="0.85" />
          <circle className="pulse" cx="90" cy="88" r="12" fill="#ff5fc6" fillOpacity="0.22" />
          <circle cx="90" cy="88" r="8" fill="url(#bd-orb)" />
          <circle cx="90" cy="88" r="8" fill="none" stroke="#ffffff" strokeOpacity="0.4" strokeWidth="1" />
          <ellipse cx="87.5" cy="85.5" rx="2.6" ry="1.8" fill="#ffffff" fillOpacity="0.6" />

          {mira && <path d="M62 96 Q90 88 118 96 L124 112 Q90 120 56 112 Z" fill="url(#bd-pants)" stroke="url(#bd-brand)" strokeWidth="1.6" strokeOpacity="0.8" />}

          {/* left arm (waves, cheers) */}
          <g className="armL">
            <rect x="62" y="66" width="12" height="24" rx="6" fill="url(#bd-shirt)" />
            <rect x="62" y="83" width="12" height="4" rx="2" fill="#45e3f2" />
            <circle cx="68" cy="92" r="6.4" fill="url(#bd-skin)" />
          </g>

          {/* right arm (holds the tools) */}
          <g className="armR">
            <g className="tool tool-scan">
              <line x1="112" y1="94" x2="112" y2="106" stroke="#d9d2f5" strokeWidth="3.4" strokeLinecap="round" />
              <circle cx="112" cy="116" r="9.5" fill="#45e3f2" fillOpacity="0.22" stroke="#45e3f2" strokeWidth="3.2" />
              <path d="M107 112 Q110 109 114 110" stroke="#ffffff" strokeOpacity="0.85" strokeWidth="1.7" fill="none" strokeLinecap="round" />
            </g>
            <g className="tool tool-clean">
              <line x1="112" y1="94" x2="112" y2="114" stroke="#d9d2f5" strokeWidth="3.4" strokeLinecap="round" />
              <path d="M102 114 H122 L126 128 H98 Z" fill="url(#bd-bristle)" />
              <path d="M106 118 V127 M112 118 V127 M118 118 V127" stroke="#ffffff" strokeOpacity="0.35" strokeWidth="1" />
            </g>
            <rect x="106" y="66" width="12" height="24" rx="6" fill="url(#bd-shirt)" />
            <rect x="106" y="83" width="12" height="4" rx="2" fill="#ff5fc6" />
            <circle cx="112" cy="92" r="6.4" fill="url(#bd-skin)" />
          </g>

          {/* head: hood with cat ears, round face, soft fringe */}
          <g className="head">
            {mira ? (
              <>
                {/* twin pigtails with glowing ties */}
                <g className="tailL">
                  <path d="M58 40 C40 44 36 70 46 88 C52 76 56 62 62 52 Z" fill="url(#bd-hair2)" />
                  <circle cx="57" cy="40" r="4.4" fill="#45e3f2" />
                </g>
                <g className="tailR">
                  <path d="M122 40 C140 44 144 70 134 88 C128 76 124 62 118 52 Z" fill="url(#bd-hair2)" />
                  <circle cx="123" cy="40" r="4.4" fill="#ff5fc6" />
                </g>
                <ellipse cx="90" cy="48" rx="36" ry="33" fill="url(#bd-hair2)" />
              </>
            ) : (
              <>
                <polygon points="58,34 56,4 82,22" fill="url(#bd-shirt)" />
                <polygon points="122,34 124,4 98,22" fill="url(#bd-shirt)" />
                <polygon points="62,28 61,12 74,22" fill="#ff5fc6" fillOpacity="0.9" />
                <polygon points="118,28 119,12 106,22" fill="#45e3f2" fillOpacity="0.9" />
                <ellipse cx="90" cy="52" rx="37" ry="31" fill="url(#bd-shirt)" />
              </>
            )}
            <circle cx="90" cy="46" r="29.5" fill="url(#bd-skin)" />
            <circle cx="70" cy="58" r="5" fill="#ff7aa8" fillOpacity="0.38" />
            <circle cx="110" cy="58" r="5" fill="#ff7aa8" fillOpacity="0.38" />
            {/* fringe */}
            <path d="M61 44 C58 22 74 13 90 13 C106 13 122 22 119 44 C115 33 109 31 102 36 C97 29 83 29 78 36 C71 31 65 33 61 44 Z" fill={mira ? 'url(#bd-hair2)' : 'url(#bd-hair)'} />
            <path d="M72 22 Q82 15 94 19" stroke="#ffffff" strokeOpacity="0.2" strokeWidth="2.2" fill="none" strokeLinecap="round" />
            {/* glowing antenna */}
            {mira ? (
              <g className="ahoge">
                {/* bow */}
                <path d="M96 14 L108 6 L108 22 Z" fill="#ff5fc6" />
                <path d="M96 14 L84 6 L84 22 Z" fill="#ff5fc6" />
                <circle cx="96" cy="14" r="3.6" fill="#ffd3f1" />
              </g>
            ) : (
              <g className="ahoge">
                <path d="M90 14 C88 6 94 2 98 0" stroke="url(#bd-hair)" strokeWidth="3" fill="none" strokeLinecap="round" />
                <circle cx="98" cy="0" r="4.2" fill="#45e3f2" />
                <circle cx="97" cy="-1" r="1.4" fill="#ffffff" />
              </g>
            )}
            {/* infinity visor in the theme gradient */}
            <path className="glow" d="M90 47 C86 35 65 35 65 47 C65 59 86 59 90 47 C94 35 115 35 115 47 C115 59 94 59 90 47 Z" fill="none" stroke="#45e3f2" strokeWidth="10" strokeOpacity="0" />
            <path d="M90 47 C86 35 65 35 65 47 C65 59 86 59 90 47 C94 35 115 35 115 47 C115 59 94 59 90 47 Z" fill="#ffffff" fillOpacity="0.95" stroke="url(#bd-brand)" strokeWidth="4.8" strokeLinejoin="round" />
            <g className="blink">
              <g className="eyes">
                <circle cx="77.5" cy="47" r="6.6" fill="url(#bd-iris)" />
                <circle cx="102.5" cy="47" r="6.6" fill="url(#bd-iris)" />
                <circle cx="77.5" cy="47" r="3" fill="#1b0f3a" />
                <circle cx="102.5" cy="47" r="3" fill="#1b0f3a" />
                <circle cx="75.4" cy="44.6" r="1.9" fill="#ffffff" />
                <circle cx="100.4" cy="44.6" r="1.9" fill="#ffffff" />
                <circle cx="79.6" cy="49.6" r="0.9" fill="#ffffff" />
                <circle cx="104.6" cy="49.6" r="0.9" fill="#ffffff" />
              </g>
            </g>
            {mira && (
              <g stroke="#2a1450" strokeWidth="2" strokeLinecap="round" fill="none">
                <path d="M70 41 L66.5 38.5 M73 39.5 L71.5 36" />
                <path d="M110 41 L113.5 38.5 M107 39.5 L108.5 36" />
              </g>
            )}
            <path className="smile" d="M85 62 Q90 66.5 95 62" stroke="#c2506a" strokeWidth="2.2" fill="none" strokeLinecap="round" />
            <ellipse className="open" cx="90" cy="63.5" rx="4" ry="3.4" fill="#8a2040" />
            {/* headset, only while Game Mode starts */}
            <g className="headset">
              <path d="M62 44 C58 12 122 12 118 44" stroke="#1d1538" strokeWidth="4.4" fill="none" strokeLinecap="round" />
              <rect x="55" y="40" width="10" height="17" rx="5" fill="#45e3f2" />
              <rect x="115" y="40" width="10" height="17" rx="5" fill="#ff5fc6" />
            </g>
          </g>
        </g>

        <g className="stars">
          <circle className="star st1" cx="72" cy="6" r="3" fill="#ffd45e" />
          <circle className="star st2" cx="90" cy="2" r="2.6" fill="#ff5fc6" />
          <circle className="star st3" cx="108" cy="6" r="3" fill="#45e3f2" />
        </g>

        <g className="zzs" fill="#b9a8ff" fontFamily="monospace" fontWeight="700">
          <text className="zz z1" x="122" y="26" fontSize="13">z</text>
          <text className="zz z2" x="132" y="14" fontSize="10">z</text>
        </g>

        {/* sparkles for cleaning and cheering */}
        <g className="sparks">
          <circle className="spark s1" cx="142" cy="96" r="2.8" fill="#45e3f2" />
          <circle className="spark s2" cx="152" cy="102" r="2.2" fill="#ff5fc6" />
          <circle className="spark s3" cx="134" cy="104" r="2" fill="#9b7cff" />
          <circle className="spark s4" cx="158" cy="92" r="2" fill="#ffffff" />
        </g>
      </g>
    </svg>
  );
}
