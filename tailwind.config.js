/** @type {import('tailwindcss').Config} */
const v = (name) => `rgb(var(--${name}) / <alpha-value>)`;

export default {
  content: ['./index.html', './src/**/*.{ts,tsx}'],
  theme: {
    extend: {
      colors: {
        canvas: v('canvas'),
        sunken: v('sunken'),
        surface: v('surface'),
        raised: v('raised'),
        line: v('line'),
        // Overlay tones: white on the dark themes, plum on Daylight.
        fg: v('fg'),
        shade: v('shade'),
        ink: { DEFAULT: v('ink'), 2: v('ink-2'), 3: v('ink-3') },
        // Brand: violet is the action colour, cyan means healthy/safe, pink is energy (Game Mode, the orb).
        indigo: v('indigo'),
        mint: v('mint'),
        magenta: v('magenta'),
        ok: v('ok'),
        warn: v('warn'),
        bad: v('bad'),
        // Module tints
        m: {
          care: v('m-care'),
          clean: v('m-clean'),
          protect: v('m-protect'),
          perf: v('m-perf'),
          apps: v('m-apps'),
          clutter: v('m-clutter'),
          game: v('m-game'),
        },
      },
      fontFamily: {
        display: ['"Bricolage Grotesque Variable"', 'Segoe UI Variable Display', 'Segoe UI', 'sans-serif'],
        sans: ['"Onest Variable"', 'Segoe UI Variable Text', 'Segoe UI', 'system-ui', 'sans-serif'],
        mono: ['"JetBrains Mono Variable"', 'Cascadia Mono', 'Consolas', 'monospace'],
      },
      fontSize: { '2xs': ['0.6875rem', { lineHeight: '1rem' }] },
      borderRadius: { DEFAULT: '8px', lg: '14px', xl: '20px', '2xl': '26px' },
      keyframes: {
        // Transform only: fading an ancestor's opacity makes frosted glass inside it
        // render unblurred for the length of the fade, which shows as a flicker.
        'fade-up': { from: { transform: 'translateY(8px)' }, to: { transform: 'none' } },
        sweep: { from: { transform: 'rotate(0deg)' }, to: { transform: 'rotate(360deg)' } },
        shimmer: { from: { backgroundPosition: '-200% 0' }, to: { backgroundPosition: '200% 0' } },
        breathe: { '0%,100%': { transform: 'scale(1)', opacity: 0.85 }, '50%': { transform: 'scale(1.06)', opacity: 1 } },
        drift: { '0%,100%': { transform: 'translate3d(0,0,0)' }, '50%': { transform: 'translate3d(2%, -2%, 0)' } },
      },
      animation: {
        'fade-up': 'fade-up 320ms cubic-bezier(.2,.8,.2,1) both',
        sweep: 'sweep 2.2s linear infinite',
        shimmer: 'shimmer 1.6s linear infinite',
        breathe: 'breathe 3.2s ease-in-out infinite',
        drift: 'drift 24s ease-in-out infinite',
      },
    },
  },
  plugins: [],
};
