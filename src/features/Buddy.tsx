import type { Ref } from 'react';
import { DEFAULT_LOOK, HATS, SKINS, TEES, VISORS, type Look } from '../lib/look';

export type BuddyState =
  | 'idle'
  | 'wave'
  | 'scan'
  | 'clean'
  | 'cheer'
  | 'game'
  | 'run'
  | 'press'
  | 'sleep'
  | 'walk'
  | 'dizzy'
  | 'fly'
  | 'super'
  | 'sit'
  | 'lie'
  | 'getup'
  | 'annoyed'
  | 'music';
export type BuddyKind = 'nex' | 'mira';

/**
 * The desktop buddy: a chunky toy-like hero with headphones, a holographic visor and a
 * tie-dye tee (Nex wears a white beanie, Mira has pigtails and a bow). Layered SVG with
 * gradients and rim light for the soft 3D look, moved with CSS transforms only (no canvas,
 * no 3D engine, no images), so it costs almost nothing.
 */
export function Buddy({
  state,
  paused,
  onClick,
  svgRef,
  kind = 'nex',
  moving,
  look = DEFAULT_LOOK,
  scale = 1,
}: {
  state: BuddyState;
  paused: boolean;
  onClick: () => void;
  svgRef?: Ref<SVGSVGElement>;
  kind?: BuddyKind;
  moving?: boolean;
  look?: Look;
  scale?: number;
}) {
  const hat = HATS[look.hat] ?? HATS.white;
  const tee = TEES[look.tee] ?? TEES.tiedye;
  const vis = VISORS[look.visor] ?? VISORS.aurora;
  const skin = SKINS[look.skin] ?? SKINS.light;
  const mira = kind === 'mira';
  const name = mira ? 'Mira' : 'Nex';
  return (
    <svg
      ref={svgRef}
      viewBox="0 0 180 132"
      width={144 * scale}
      height={106 * scale}
      className={`bd${paused ? ' bd-paused' : ''}`}
      data-s={state}
      data-m={moving ? '1' : undefined}
      onClick={onClick}
      role="button"
      aria-label={`${name}, your desktop buddy. Click for a tip, double-click to drop them.`}
    >
      <defs>
        <linearGradient id="bd-brand" x1="0" y1="0" x2="1" y2="0">
          <stop offset="0" stopColor="#ff5fc6" />
          <stop offset="0.52" stopColor="#9b7cff" />
          <stop offset="1" stopColor="#45e3f2" />
        </linearGradient>
        <radialGradient id="bd-skin" cx="0.38" cy="0.3" r="0.85">
          <stop offset="0" stopColor={skin.c[0]} />
          <stop offset="0.6" stopColor={skin.c[1]} />
          <stop offset="1" stopColor={skin.c[2]} />
        </radialGradient>
        <linearGradient id="bd-tee" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor={tee.c[0]} />
          <stop offset="0.5" stopColor={tee.c[1]} />
          <stop offset="1" stopColor={tee.c[2]} />
        </linearGradient>
        <radialGradient id="bd-blotch" cx="0.5" cy="0.5" r="0.5">
          <stop offset="0" stopColor="#ffffff" stopOpacity="0.5" />
          <stop offset="1" stopColor="#ffffff" stopOpacity="0" />
        </radialGradient>
        <linearGradient id="bd-hair" x1="0" y1="0" x2="0.4" y2="1">
          <stop offset="0" stopColor="#3a3050" />
          <stop offset="1" stopColor="#0c0818" />
        </linearGradient>
        <linearGradient id="bd-hair2" x1="0" y1="0" x2="0.4" y2="1">
          <stop offset="0" stopColor={hat.hair[0]} />
          <stop offset="0.55" stopColor={hat.hair[1]} />
          <stop offset="1" stopColor={hat.hair[2]} />
        </linearGradient>
        <linearGradient id="bd-beanie" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor={hat.rim} />
          <stop offset="1" stopColor={hat.top} />
        </linearGradient>
        <linearGradient id="bd-pants" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#4b3f8f" />
          <stop offset="1" stopColor="#1d1442" />
        </linearGradient>
        <linearGradient id="bd-phone" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#3b3552" />
          <stop offset="1" stopColor="#0e0a1c" />
        </linearGradient>
        <linearGradient id="bd-visor" x1="0" y1="0" x2="1" y2="0.4">
          <stop offset="0" stopColor={vis.c[0]} />
          <stop offset="0.3" stopColor={vis.c[1]} />
          <stop offset="0.65" stopColor={vis.c[2]} />
          <stop offset="1" stopColor={vis.c[3]} />
        </linearGradient>
        <radialGradient id="bd-iris" cx="0.4" cy="0.35" r="0.85">
          <stop offset="0" stopColor="#a8683a" />
          <stop offset="1" stopColor="#3a1d0e" />
        </radialGradient>
        <linearGradient id="bd-cape" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#ff5fc6" />
          <stop offset="1" stopColor="#6d3bd6" />
        </linearGradient>
        <linearGradient id="bd-bristle" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#ff9ee0" />
          <stop offset="1" stopColor="#c44cff" />
        </linearGradient>
      </defs>

      <ellipse className="shadow" cx="90" cy="131" rx="30" ry="3.6" fill="#000" fillOpacity="0.28" />
      <g className="all">
        {/* hero cape, only while flying or pressing */}
        <g className="cape">
          <path d="M70 68 C48 84 42 112 50 128 C66 116 80 104 90 100 C100 104 114 116 130 128 C138 112 132 84 110 68 Z" fill="url(#bd-cape)" />
          <path d="M70 68 C60 80 56 96 56 108" stroke="#ffffff" strokeOpacity="0.35" strokeWidth="1.6" fill="none" strokeLinecap="round" />
        </g>

        {/* chubby legs and glowing sneakers */}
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
          {/* tie-dye tee */}
          <rect x="65" y="64" width="50" height="42" rx="16" fill="url(#bd-tee)" />
          <circle cx="76" cy="74" r="13" fill="url(#bd-blotch)" />
          <circle cx="106" cy="96" r="14" fill="url(#bd-blotch)" />
          <circle cx="98" cy="70" r="8" fill="#45e3f2" fillOpacity="0.3" />
          <circle className="pulse" cx="90" cy="87" r="16" fill="#ffffff" fillOpacity="0.1" />
          <g fill="#ffffff" fontFamily="Georgia, serif" fontWeight="800" textAnchor="middle" fillOpacity="0.95">
            <text x="90" y="79" fontSize="6.2">STAY</text>
            <text x="90" y="86.5" fontSize="7.4">FOCUSED</text>
            <text x="90" y="92" fontSize="4.2">AND</text>
            <text x="90" y="99.5" fontSize="7.4">CREATE</text>
          </g>
          {mira && <path d="M60 98 Q90 90 120 98 L128 114 Q90 122 52 114 Z" fill="url(#bd-pants)" stroke="url(#bd-brand)" strokeWidth="1.6" strokeOpacity="0.8" />}
          <path d="M70 66 Q90 60 110 66" stroke="#ffffff" strokeOpacity="0.28" strokeWidth="2" fill="none" strokeLinecap="round" />
          <path d="M80 66 Q90 71 100 66" stroke="#000000" strokeOpacity="0.22" strokeWidth="2.4" fill="none" strokeLinecap="round" />
          <path d="M68 100 Q74 92 71 82 M112 102 Q106 94 109 84" stroke="#000000" strokeOpacity="0.14" strokeWidth="2.2" fill="none" strokeLinecap="round" />
          <path d="M67 70 C66 80 67 92 70 100" stroke="#ffffff" strokeOpacity="0.2" strokeWidth="2" fill="none" strokeLinecap="round" />

          {/* left arm (waves, cheers) */}
          <g className="armL">
            <rect x="60" y="65" width="14" height="19" rx="7" fill="url(#bd-tee)" />
            <rect x="63" y="80" width="8" height="10" rx="4" fill="url(#bd-skin)" />
            <circle cx="67" cy="92" r="6.2" fill="url(#bd-skin)" />
          </g>

          {/* right arm (presses buttons, holds the tools) */}
          <g className="armR">
            <g className="tool tool-scan">
              <line x1="113" y1="94" x2="113" y2="106" stroke="#d9d2f5" strokeWidth="3.4" strokeLinecap="round" />
              <circle cx="113" cy="116" r="9.5" fill="#45e3f2" fillOpacity="0.22" stroke="#45e3f2" strokeWidth="3.2" />
              <path d="M108 112 Q111 109 115 110" stroke="#ffffff" strokeOpacity="0.85" strokeWidth="1.7" fill="none" strokeLinecap="round" />
            </g>
            <g className="tool tool-clean">
              <line x1="113" y1="94" x2="113" y2="114" stroke="#d9d2f5" strokeWidth="3.4" strokeLinecap="round" />
              <path d="M103 114 H123 L127 128 H99 Z" fill="url(#bd-bristle)" />
              <path d="M107 118 V127 M113 118 V127 M119 118 V127" stroke="#ffffff" strokeOpacity="0.35" strokeWidth="1" />
            </g>
            <g className="sleeveR">
              <rect x="106" y="65" width="14" height="19" rx="7" fill="url(#bd-tee)" />
              <rect x="109" y="80" width="8" height="10" rx="4" fill="url(#bd-skin)" />
            </g>
            <circle className="handR" cx="113" cy="92" r="6.2" fill="url(#bd-skin)" />
            <circle className="fist-glow" cx="113" cy="92" r="9" fill="#45e3f2" fillOpacity="0" />
          </g>

          {/* head */}
          <g className="head">
            {mira && (
              <>
                <g className="tailL">
                  <path d="M58 42 C40 46 36 72 46 90 C52 78 56 64 62 54 Z" fill="url(#bd-hair2)" />
                  <circle cx="57" cy="42" r="4.4" fill="#45e3f2" />
                </g>
                <g className="tailR">
                  <path d="M122 42 C140 46 144 72 134 90 C128 78 124 64 118 54 Z" fill="url(#bd-hair2)" />
                  <circle cx="123" cy="42" r="4.4" fill="#ff5fc6" />
                </g>
                <ellipse cx="90" cy="46" rx="35" ry="32" fill="url(#bd-hair2)" />
              </>
            )}
            <circle cx="90" cy="49" r="29.5" fill="url(#bd-skin)" />
            <ellipse cx="82" cy="30" rx="9" ry="4" fill="#ffffff" fillOpacity="0.28" />
            <path d="M74 70 Q90 78 106 70" stroke="#000000" strokeOpacity="0.07" strokeWidth="5" fill="none" strokeLinecap="round" />
            <circle cx="70" cy="60" r="5" fill="#ff7aa8" fillOpacity="0.4" />
            <circle cx="110" cy="60" r="5" fill="#ff7aa8" fillOpacity="0.4" />
            {/* hair under the hat */}
            <path
              d="M61 46 C58 28 72 22 90 22 C108 22 122 28 119 46 C115 36 108 34 101 38 C96 31 84 31 79 38 C72 34 65 36 61 46 Z"
              fill={mira ? 'url(#bd-hair2)' : 'url(#bd-hair)'}
            />
            {!mira && (
              <>
                {/* knit beanie */}
                <path d="M57 38 C54 10 74 2 90 2 C106 2 126 10 123 38 Z" fill="url(#bd-beanie)" />
                <path d="M66 36 C66 20 70 10 74 6 M78 36 C78 20 80 9 82 4 M90 36 L90 3 M102 36 C102 20 100 9 98 4 M114 36 C114 20 110 10 106 6" stroke={hat.fold} strokeWidth="1.2" fill="none" />
                <rect x="55" y="30" width="70" height="13" rx="6.5" fill={hat.rim} />
                <path d="M60 36 H120 M60 40 H120" stroke={hat.fold} strokeOpacity="0.7" strokeWidth="1" />
                <path d="M64 12 Q76 5 90 5" stroke="#ffffff" strokeOpacity="0.9" strokeWidth="2.4" fill="none" strokeLinecap="round" />
              </>
            )}
            {mira && (
              <g className="ahoge">
                <path d="M96 14 L108 6 L108 22 Z" fill="#ff5fc6" />
                <path d="M96 14 L84 6 L84 22 Z" fill="#ff5fc6" />
                <circle cx="96" cy="14" r="3.6" fill="#ffd3f1" />
              </g>
            )}

            {/* eyes, seen through the visor */}
            <g className="blink">
              <g className="eyes">
                <ellipse cx="77" cy="49" rx="6.6" ry="7" fill="#ffffff" />
                <ellipse cx="103" cy="49" rx="6.6" ry="7" fill="#ffffff" />
                <circle cx="77.6" cy="49.4" r="5" fill="url(#bd-iris)" />
                <circle cx="103.6" cy="49.4" r="5" fill="url(#bd-iris)" />
                <circle cx="77.6" cy="49.4" r="2.4" fill="#1a0c06" />
                <circle cx="103.6" cy="49.4" r="2.4" fill="#1a0c06" />
                <circle cx="75.6" cy="46.8" r="1.8" fill="#ffffff" />
                <circle cx="101.6" cy="46.8" r="1.8" fill="#ffffff" />
                <circle cx="79.6" cy="51.6" r="0.9" fill="#ffffff" />
                <circle cx="105.6" cy="51.6" r="0.9" fill="#ffffff" />
              </g>
            </g>
            {/* holographic visor */}
            <path className="glow" d="M63 46 Q63 40 71 40 L109 40 Q117 40 117 46 L117 56 Q117 62 109 62 L99 62 Q93 62 90 57 Q87 62 81 62 L71 62 Q63 62 63 56 Z" fill="none" stroke="#45e3f2" strokeWidth="9" strokeOpacity="0" />
            <path d="M63 46 Q63 40 71 40 L109 40 Q117 40 117 46 L117 56 Q117 62 109 62 L99 62 Q93 62 90 57 Q87 62 81 62 L71 62 Q63 62 63 56 Z" fill="url(#bd-visor)" fillOpacity="0.62" stroke="url(#bd-visor)" strokeWidth="2.4" strokeLinejoin="round" />
            <path d="M68 44 Q72 42 84 42 M96 42 L106 42" stroke="#ffffff" strokeOpacity="0.75" strokeWidth="2" fill="none" strokeLinecap="round" />
            {mira && (
              <g stroke="#2a1450" strokeWidth="2" strokeLinecap="round" fill="none">
                <path d="M70 43 L66.5 40.5 M73 41.6 L71.5 38" />
                <path d="M110 43 L113.5 40.5 M107 41.6 L108.5 38" />
              </g>
            )}
            {/* angry brows, only when annoyed */}
            <g className="brow" stroke="#1a0c06" strokeWidth="3.2" strokeLinecap="round" fill="none">
              <path d="M69 38 L84 43" />
              <path d="M111 38 L96 43" />
            </g>
            <path className="vein" d="M104 29 l3 -3 m-3 3 l-3 -3 m3 3 l3 3 m-3 -3 l-3 3" stroke="#ff4d6d" strokeWidth="2" strokeLinecap="round" />
            <path className="smile" d="M84 68 Q90 73 96 68" stroke="#b5485f" strokeWidth="2.4" fill="none" strokeLinecap="round" />
            <path className="frown" d="M84 71 Q90 66 96 71" stroke="#b5485f" strokeWidth="2.4" fill="none" strokeLinecap="round" />
            <ellipse className="open" cx="90" cy="69" rx="4" ry="3.4" fill="#8a2040" />

            {/* over-ear headphones */}
            <path d="M56 50 C52 -6 128 -6 124 50" stroke="url(#bd-phone)" strokeWidth="5.5" fill="none" strokeLinecap="round" />
            <path d="M62 24 C70 6 90 1 104 5" stroke="#ffffff" strokeOpacity="0.3" strokeWidth="1.6" fill="none" strokeLinecap="round" />
            <g className="cupL">
              <rect x="47" y="38" width="15" height="26" rx="7.5" fill="url(#bd-phone)" />
              <rect x="49.5" y="41" width="10" height="20" rx="5" fill="none" stroke="#45e3f2" strokeWidth="1.8" />
              <circle className="cup-glow" cx="54.5" cy="51" r="4" fill="#45e3f2" fillOpacity="0.55" />
            </g>
            <g className="cupR">
              <rect x="118" y="38" width="15" height="26" rx="7.5" fill="url(#bd-phone)" />
              <rect x="120.5" y="41" width="10" height="20" rx="5" fill="none" stroke="#ff5fc6" strokeWidth="1.8" />
              <circle className="cup-glow" cx="125.5" cy="51" r="4" fill="#ff5fc6" fillOpacity="0.55" />
            </g>
            {mira && (
              <g>
                <polygon points="49,40 46,28 58,36" fill="url(#bd-phone)" />
                <polygon points="131,40 134,28 122,36" fill="url(#bd-phone)" />
              </g>
            )}
            {/* mic boom, only while Game Mode starts */}
            <g className="headset">
              <path d="M52 62 C54 78 70 80 80 76" stroke="#1d1538" strokeWidth="2.6" fill="none" strokeLinecap="round" />
              <circle cx="82" cy="76" r="3.2" fill="#45e3f2" />
            </g>
          </g>
        </g>

        <g className="stars">
          <circle className="star st1" cx="72" cy="-6" r="3" fill="#ffd45e" />
          <circle className="star st2" cx="90" cy="-10" r="2.6" fill="#ff5fc6" />
          <circle className="star st3" cx="108" cy="-6" r="3" fill="#45e3f2" />
        </g>

        <g className="notes" fill="#b9a8ff" fontFamily="Georgia, serif" fontWeight="700">
          <text className="note n1" x="134" y="30" fontSize="14">♪</text>
          <text className="note n2" x="26" y="26" fontSize="12">♫</text>
        </g>

        <g className="zzs" fill="#b9a8ff" fontFamily="monospace" fontWeight="700">
          <text className="zz z1" x="128" y="22" fontSize="13">z</text>
          <text className="zz z2" x="138" y="10" fontSize="10">z</text>
        </g>

        {/* sparkles for cleaning and cheering */}
        <g className="sparks">
          <circle className="spark s1" cx="142" cy="96" r="2.8" fill="#45e3f2" />
          <circle className="spark s2" cx="152" cy="102" r="2.2" fill="#ff5fc6" />
          <circle className="spark s3" cx="134" cy="104" r="2" fill="#9b7cff" />
          <circle className="spark s4" cx="158" cy="92" r="2" fill="#ffffff" />
        </g>
      </g>
      <g className="lines" stroke="#ffffff" strokeLinecap="round" strokeWidth="2">
        <path d="M4 54 H34" strokeOpacity="0.6" />
        <path d="M0 70 H30" strokeOpacity="0.4" />
        <path d="M6 86 H36" strokeOpacity="0.5" />
      </g>
    </svg>
  );
}
