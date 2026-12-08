# NEXORA launch film: source

Everything needed to rebuild the 63-second launch film on the website and README.
No links, dates or version numbers appear in the film, so it can stay up for months.

| File | What it is |
|---|---|
| `promo.html` | The whole film as one HTML page. `window.render(t)` draws the frame at `t` seconds. All timing lives here. |
| `shots/` | App screenshots (1440x900) used inside the film. |
| `icons/`, `fonts/`, `icon.svg` | Feature icons, the brand fonts and the logo. |
| `music.py` | Synthesised score and sound design (numpy only), 63 s, 48 kHz. |
| `voiceover.py` | Narration with the open Kokoro voice model (Apache-2.0, voice `af_heart`). Each line has its start time. |
| `render.mjs` | Renders `promo.html` frame by frame with headless Chrome and pipes it to ffmpeg. |
| `build.sh` | Runs all of the above, mixes voice over music (ducked, -16 LUFS) and writes `website/media/nexora-promo.{mp4,webm}` and the poster. |

## Rebuild

```bash
cd tools/promo
npm install                    # playwright-core
pip install numpy soundfile kokoro-onnx
# Kokoro model files: github.com/thewh1teagle/kokoro-onnx/releases (model-files-v1.0)
./build.sh /path/kokoro-v1.0.onnx /path/voices-v1.0.bin
```

Set `CHROME=/path/to/chrome` if Chrome isn't installed in the usual place.

## Changing it

- **A line of narration:** edit the text or start time in `voiceover.py`. It prints where each line starts and ends, so you can check nothing overlaps.
- **A scene:** each scene in `promo.html` is a block of timed `set()` calls inside `render(t)`. `npm run proof` renders stills at key moments into `out/proof/` so you can check a change in seconds before rendering the whole film.
- **A screenshot:** replace the file in `shots/` with a 1440x900 capture of the app (`npm run build` in the repo root, then `npx vite preview`, opened with `?capture`).
- **Length:** change `DURATION` in `promo.html`, `DUR` in `music.py` and `TOTAL` in `voiceover.py` together.
