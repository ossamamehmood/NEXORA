"""Voiceover for the launch film.

Voice: Kokoro v1.0 (Apache-2.0), voice "af_heart", run locally with kokoro-onnx.
Model files: https://github.com/thewh1teagle/kokoro-onnx/releases/tag/model-files-v1.0

    pip install kokoro-onnx soundfile numpy
    python voiceover.py path/to/kokoro-v1.0.onnx path/to/voices-v1.0.bin

Writes voice.wav (48 kHz). Each line starts on the second its words appear in promo.html.
Mix with music.wav (music ducked under the voice) and normalise to -16 LUFS:

    ffmpeg -i music.wav -i voice.wav -filter_complex "[1:a]aformat=sample_rates=48000:channel_layouts=stereo,highpass=f=80,acompressor=threshold=-20dB:ratio=3:attack=5:release=80,equalizer=f=3500:t=q:w=1:g=2,asplit=2[vo][sc];[0:a]volume=0.85[mu];[mu][sc]sidechaincompress=threshold=0.03:ratio=6:attack=20:release=400[duck];[duck][vo]amix=inputs=2:normalize=0:weights=1 1.15,loudnorm=I=-16:TP=-1.5:LRA=11" final.wav
"""
import sys

import numpy as np
import soundfile as sf
from kokoro_onnx import Kokoro

# (start second, line)
LINES = [
    (0.8, "Remember when your PC felt new?"),
    (3.65, "Fast."),
    (4.45, "Quiet."),
    (5.3, "Yours."),
    (7.0, "Over time, it fills up."),
    (9.0, "Caches."),
    (9.9, "Leftovers."),
    (10.95, "Apps you never asked for."),
    (14.3, "Nexora brings it back."),
    (17.4, "One scan checks everything. Junk, protection, memory, updates and clutter."),
    (22.6, "And nothing changes until you say so."),
    (25.5, "See every file first."),
    (28.0, "Change your mind? Restore it."),
    (31.0, "And when it's time to play, Game Mode clears the way, then puts it all back."),
    (37.6, "Then see the difference, measured in real frames."),
    (41.7, "Uninstall apps completely. Leftovers included."),
    (45.8, "It repairs Windows, updates itself, and checks in every week."),
    (50.4, "No account. No tracking. Free, and open source."),
    (55.0, "Nexora."),
    (56.15, "A cleaner PC. Nothing broken."),
]
TOTAL = 63.0
OUT_SR = 48000


def trim(a, thr=0.01):
    idx = np.where(np.abs(a) > thr)[0]
    return a[max(0, idx[0] - 240): idx[-1] + 1200]


def main(model, voices):
    k = Kokoro(model, voices)
    track = np.zeros(int(TOTAL * OUT_SR), dtype=np.float32)
    for start, text in LINES:
        audio, sr = k.create(text, voice="af_heart", speed=0.93, lang="en-us")
        audio = trim(audio)
        up = np.interp(np.arange(0, len(audio), sr / OUT_SR), np.arange(len(audio)), audio).astype(np.float32)
        s0 = int(start * OUT_SR)
        track[s0:s0 + len(up)] += up[: len(track) - s0]
        print(f"{start:6.2f}-{start + len(audio) / sr:6.2f}  {text}")
    sf.write("voice.wav", track / np.abs(track).max() * 0.9, OUT_SR)


if __name__ == "__main__":
    main(*sys.argv[1:3])
