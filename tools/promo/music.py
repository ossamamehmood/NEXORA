"""Synthesised score and sound design for the NEXORA promo (63 s, 48 kHz stereo).

Emotional arc: tender piano intro, a cold tightening middle as the PC fills up,
a bloom at the logo reveal, a warm driving groove through the product, a lift
for Game Mode, a bright run through the newer tools, a breath before the
finale, and a resolving chord.
"""
import numpy as np
from scipy.io import wavfile
from scipy.signal import butter, sosfilt, fftconvolve

SR = 48000
DUR = 63.0
N = int(SR * DUR)
L = np.zeros(N)
R = np.zeros(N)
rng = np.random.default_rng(3)
BPM = 96
BEAT = 60 / BPM


def note_hz(n):
    return 440.0 * 2 ** ((n - 69) / 12)


def env(n, a, d, s, r_len, hold):
    """ADSR in samples."""
    a, d, r_len = max(1, int(a * SR)), max(1, int(d * SR)), max(1, int(r_len * SR))
    hold = max(0, int(hold * SR))
    e = np.concatenate([np.linspace(0, 1, a), np.linspace(1, s, d), np.full(hold, s), np.linspace(s, 0, r_len)])
    return e[:n] if len(e) >= n else np.pad(e, (0, n - len(e)))


def add(sig, t0, pan=0.0, gain=1.0):
    i = int(t0 * SR)
    if i >= N:
        return
    sig = sig[: N - i]
    lg, rg = np.cos((pan + 1) * np.pi / 4), np.sin((pan + 1) * np.pi / 4)
    L[i : i + len(sig)] += sig * gain * lg
    R[i : i + len(sig)] += sig * gain * rg


def lp(x, hz, order=2):
    return sosfilt(butter(order, hz, 'low', fs=SR, output='sos'), x)


def hp(x, hz, order=2):
    return sosfilt(butter(order, hz, 'high', fs=SR, output='sos'), x)


def piano(n, dur, vel=0.5):
    f = note_hz(n)
    t = np.arange(int(SR * (dur + 2.5))) / SR
    s = sum(a * np.sin(2 * np.pi * f * k * t + k) for k, a in [(1, 1), (2, 0.42), (3, 0.18), (4, 0.09), (6, 0.03)])
    s *= np.exp(-t * (1.6 + f / 900)) * (1 - np.exp(-t * 400))
    return s * vel * 0.35


def pad(notes, dur, bright=0.5, cold=0.0):
    t = np.arange(int(SR * dur)) / SR
    s = np.zeros_like(t)
    for n in notes:
        f = note_hz(n)
        for det in (-0.12, 0.0, 0.13):
            ph = rng.uniform(0, 6.28)
            saw = 2 * ((t * f * 2 ** (det / 12) + ph / 6.28) % 1) - 1
            s += saw
    s /= len(notes) * 3
    s = lp(s, 500 + 2600 * bright - 300 * cold)
    s *= env(len(t), 1.2, 0.5, 0.9, 1.6, dur - 3.3)
    return s * 0.32


def kick(v=1.0):
    t = np.arange(int(SR * 0.5)) / SR
    f = 48 + 110 * np.exp(-t * 28)
    s = np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-t * 7)
    s += 0.25 * np.sin(2 * np.pi * np.cumsum(f * 2) / SR) * np.exp(-t * 30)
    return s * v * 0.9


def hat(v=1.0, open_=False):
    n = int(SR * (0.25 if open_ else 0.06))
    s = hp(rng.standard_normal(n), 7500, 4) * np.exp(-np.arange(n) / SR * (14 if open_ else 70))
    return s * v * 0.16


def clap(v=1.0):
    n = int(SR * 0.3)
    t = np.arange(n) / SR
    burst = sum(np.exp(-np.clip(t - d, 0, None) * 60) * (t >= d) for d in (0, 0.012, 0.024))
    s = sosfilt(butter(2, [900, 4000], 'band', fs=SR, output='sos'), rng.standard_normal(n)) * (burst + 0.4 * np.exp(-t * 14))
    return s * v * 0.35


def boom(v=1.0):
    t = np.arange(int(SR * 3.0)) / SR
    f = 36 + 90 * np.exp(-t * 6)
    s = np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-t * 1.6)
    noise = lp(rng.standard_normal(len(t)), 2500) * np.exp(-t * 5) * 0.5
    return (s + noise) * v


def whoosh(dur=0.9, up=True, v=1.0):
    n = int(SR * dur)
    t = np.arange(n) / SR
    x = rng.standard_normal(n)
    out = np.zeros(n)
    # Sweep a band-pass by blocks.
    blocks = 24
    for b in range(blocks):
        a, z = b * n // blocks, (b + 1) * n // blocks
        p = b / (blocks - 1)
        fc = 300 * (14 ** (p if up else 1 - p))
        seg = sosfilt(butter(2, [fc * 0.7, min(fc * 1.4, 20000)], 'band', fs=SR, output='sos'), x[max(0, a - 2000) : z])
        out[a:z] = seg[-(z - a) :]
    shape = np.sin(np.pi * np.clip(t / dur, 0, 1)) ** 1.5
    return out * shape * v * 0.45


def riser(dur, v=1.0):
    n = int(SR * dur)
    t = np.arange(n) / SR
    s = whoosh(dur, True, 1.0) * (t / dur) ** 2 * 1.6
    f = 200 * 2 ** (3 * t / dur)
    s += 0.12 * np.sin(2 * np.pi * np.cumsum(f) / SR) * (t / dur) ** 3
    return s * v


def pop(v=1.0, f=900):
    t = np.arange(int(SR * 0.18)) / SR
    s = np.sin(2 * np.pi * (f + 600 * np.exp(-t * 40)) * t) * np.exp(-t * 30)
    return s * v * 0.25


def sparkle(v=1.0):
    out = np.zeros(int(SR * 1.6))
    for k, n in enumerate([88, 91, 95, 98, 100]):
        s = piano(n, 0.3, 0.35)
        i = int(k * 0.07 * SR)
        out[i : i + len(s)] += s[: len(out) - i]
    return out * v


# ---------- Harmony: D major, Dmaj9 - Bm9 - Gmaj9 - A6sus ----------
PROG = [[50, 57, 61, 64, 66], [47, 54, 57, 62, 64], [43, 50, 54, 57, 62], [45, 52, 57, 59, 64]]
COLD = [[50, 53, 57, 60], [46, 53, 58, 62], [48, 51, 55, 60], [45, 49, 52, 57]]  # darker minor turn
BAR = 4 * BEAT

# 1) Intro: tender piano, sparse (0 to 7).
for b in range(3):
    ch = PROG[b % 4]
    for k, n in enumerate([ch[0] + 12, ch[2] + 12, ch[3] + 12, ch[4] + 12, ch[3] + 12, ch[2] + 12]):
        add(piano(n, 0.5, 0.42 + 0.08 * (k == 0)), 0.4 + b * BAR + k * BEAT * 0.66, pan=-0.3 + 0.12 * k)
    add(pad([n for n in ch[:3]], BAR + 1.5, bright=0.35), 0.2 + b * BAR, gain=0.6)

# 2) Clutter: colder harmony, a ticking that accelerates, low drone (7 to 14.3).
for b in range(3):
    add(pad(COLD[b], BAR + 1.2, bright=0.2, cold=1), 6.9 + b * BAR * 0.92, gain=0.65)
tick_t = 7.2
gap = 0.5
while tick_t < 14.1:
    add(pop(0.6 + 0.4 * (tick_t - 7) / 7, 1500 + 400 * ((tick_t * 7) % 3)), tick_t, pan=float(rng.uniform(-0.6, 0.6)))
    tick_t += gap
    gap = max(0.07, gap * 0.9)
t = np.arange(int(SR * 7.2)) / SR
drone = np.sin(2 * np.pi * 36.7 * t) * 0.18 * np.clip(t / 6, 0, 1) * (1 + 0.3 * np.sin(2 * np.pi * 0.5 * t))
add(drone, 7.1)
add(riser(3.2, 1.0), 11.15)

# 3) Reveal: boom, sparkle, wide bright chord (14.35).
add(boom(1.0), 14.33)
add(sparkle(1.0), 14.4, pan=0.2)
add(pad(PROG[0] + [69, 73], 4.4, bright=0.9), 14.3, gain=1.1)
add(whoosh(0.9, False, 0.8), 14.3)

# 4) Groove: product story (17 to 30.4), Game Mode lift (31 to 36.6), newer tools (37 to 49.5).
start = 17.0
for b in range(14):
    t0 = start + b * BAR
    if t0 > 52:
        break
    gm = 30.8 <= t0 < 37.0
    calm = t0 >= 49.4
    ch = PROG[b % 4]
    add(pad(ch, BAR + 1.0, bright=0.6 + 0.3 * gm), t0, gain=0.55 if not calm else 0.4)
    # Bass.
    for k in range(4):
        tb = t0 + k * BEAT
        tt = np.arange(int(SR * BEAT * 0.95)) / SR
        f = note_hz(ch[0] - 12)
        bass = np.tanh(1.6 * np.sin(2 * np.pi * f * tt)) * env(len(tt), 0.01, 0.2, 0.6, 0.15, BEAT * 0.5)
        add(lp(bass, 400) * 0.22, tb)
    # Arp.
    for k in range(8):
        n = ch[[1, 2, 3, 4, 3, 2, 4, 1][k]] + 12
        add(piano(n, 0.25, 0.22 + 0.06 * gm), t0 + k * BEAT / 2, pan=-0.5 + k * 0.14)
    if calm:
        continue
    for k in range(4):
        tb = t0 + k * BEAT
        add(kick(0.75 + 0.25 * gm), tb)
        add(hat(0.7), tb + BEAT / 2, pan=0.3)
        if gm:
            add(hat(0.5), tb + BEAT / 4, pan=-0.3)
            add(hat(0.5), tb + 3 * BEAT / 4, pan=-0.3)
        if k in (1, 3) and (gm or b >= 2):
            add(clap(0.8 if gm else 0.5), tb)

# Product sound design.
add(whoosh(1.1, True, 0.9), 16.7)
add(whoosh(0.6, False, 0.5), 18.5, pan=-0.2)
for i, at in enumerate([19.3, 19.9, 20.5, 21.1, 21.6]):
    add(pop(0.9, 700 + 120 * i), at, pan=-0.6 if i < 3 else 0.6)
add(sparkle(0.5), 23.9)
add(whoosh(0.7, True, 0.6), 25.2)
add(whoosh(0.9, True, 0.7), 27.0, pan=0.5)
add(pop(1.0, 520), 27.9, pan=0.6)
add(whoosh(0.9, False, 0.7), 28.9, pan=-0.2)
add(sparkle(0.7), 29.7)
add(riser(1.2, 0.8), 29.3)
add(whoosh(1.0, True, 1.0), 30.3)
add(boom(0.5), 30.95)
for i, at in enumerate([31.6, 32.2, 32.8, 33.4]):
    add(pop(0.9, 900 + 150 * i), at, pan=0.6)
for i in range(4):
    add(whoosh(0.45, False, 0.5), 34.3 + i * 0.25, pan=0.4 - 0.25 * i)
add(sparkle(0.7), 35.5)
# Newer tools: measured FPS, Deep Uninstall, ongoing care.
add(whoosh(0.9, True, 0.8), 36.9)
add(whoosh(0.7, True, 0.6), 38.0, pan=0.3)
add(pop(1.0, 1100), 39.3)
for k in range(10):
    add(pop(0.35, 1500 + 90 * k), 39.4 + k * 0.12, pan=0.2)
add(sparkle(0.6), 40.6)
add(whoosh(0.8, True, 0.7), 41.5, pan=-0.3)
add(pop(0.9, 640), 42.6, pan=0.6)
for i, at in enumerate([42.9, 43.25, 43.6]):
    add(pop(0.7, 1000 + 120 * i), at, pan=-0.2)
    add(whoosh(0.6, False, 0.45), at + 0.6, pan=0.5)
for at in [44.4, 44.75, 45.1]:
    add(pop(0.8, 480), at, pan=0.7)
add(sparkle(0.6), 44.6)
add(whoosh(1.0, True, 0.8), 45.4)
for i, at in enumerate([46.4, 46.95, 47.5, 48.05]):
    add(pop(0.9, 800 + 160 * i), at, pan=0.6)
add(sparkle(0.6), 48.1)
for i, at in enumerate([50.4, 51.3, 52.2]):
    add(pop(1.0, 600 + 200 * i), at, pan=-0.5 + 0.5 * i)

# 5) Finale: breath, then the resolving swell (54.6 to 63).
add(riser(1.6, 0.8), 53.1)
add(boom(0.9), 54.75)
add(sparkle(1.0), 54.8)
add(pad(PROG[0] + [69, 73, 78], 8.2, bright=0.85), 54.7, gain=1.2)
for k, n in enumerate([74, 78, 81, 85, 86]):
    add(piano(n, 1.0, 0.4), 55.3 + k * 0.32, pan=-0.4 + 0.2 * k)
add(piano(62, 3, 0.5), 58.0)
add(piano(74, 3, 0.4), 58.0)
add(pop(0.8, 880), 58.0)

# ---------- Mix: reverb, glue, fades ----------
ir_n = int(SR * 2.8)
ir_t = np.arange(ir_n) / SR
irL = rng.standard_normal(ir_n) * np.exp(-ir_t * 2.4)
irR = rng.standard_normal(ir_n) * np.exp(-ir_t * 2.4)
irL, irR = lp(irL, 6000), lp(irR, 6000)
wetL = fftconvolve(L, irL)[:N] * 0.018
wetR = fftconvolve(R, irR)[:N] * 0.018
L2, R2 = L + wetL, R + wetR
t = np.arange(N) / SR
fade = np.clip(t / 0.6, 0, 1) * np.clip((DUR - t) / 2.2, 0, 1)
L2 *= fade
R2 *= fade
mix = np.stack([L2, R2], axis=1)
mix = np.tanh(mix * 1.4) / np.tanh(1.4)
mix /= np.max(np.abs(mix)) + 1e-9
mix *= 0.89
wavfile.write('music.wav', SR, (mix * 32767).astype(np.int16))
print('ok', mix.shape)
