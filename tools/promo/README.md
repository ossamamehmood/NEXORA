# Launch film source

The film on the website and in the README is drawn in code and rendered frame by frame.

- `promo.html`: the 50-second animation at 1920x1080. `render(t)` draws the frame at time `t` (seconds).
- `music.py`: the synthesised score and sound design (NumPy and SciPy), written to `music.wav`.
- `voiceover.py`: the narration, spoken by the open Kokoro voice model (Apache-2.0) and timed to the on-screen words. The ffmpeg mix command is in its header.

To render: put the app screenshots in `shots/`, the module gems and icons in `icons/`, and the
site fonts in `fonts/` next to `promo.html`. Then screenshot `render(f / 30)` for every frame
with a headless browser and encode at 30 fps. Mix the voiceover over `music.wav` with the music
ducked under the voice, normalised to -16 LUFS.
