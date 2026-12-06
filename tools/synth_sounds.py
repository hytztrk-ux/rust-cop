#!/usr/bin/env python3
"""Rust Cop - deterministic synth for civilian / explosion / clear .ogg.

(Music lives in tools/synth_music.py.)

Pure stdlib Python (no numpy). Encodes Ogg Vorbis through an ffmpeg that has
libvorbis. ffmpeg lookup order: $RUSTCOP_FFMPEG, $FFMPEG, PATH, then the
OBS/Overwolf copy found on the dev machine (see FALLBACK_FFMPEG).

    python tools/synth_sounds.py                 # regenerate all three + verify
    python tools/synth_sounds.py --only clear    # one file
    python tools/synth_sounds.py --verify        # only measure existing output

Matches existing assets: 44100 Hz, mono (the game plays effects flat, not
spatial), Vorbis. Fixed seeds -> identical PCM on every run.

Design toolkit: PolyBLEP oscillators in detuned unison, TPT state-variable
filters with per-sample cutoff sweeps, FM operators, soft saturation, and a
small room (multi-tap early reflections + diffused 4-line FDN) so each sound
sits in the same dockyard space instead of a vacuum.
"""
import argparse, glob, math, os, random, shutil, struct, subprocess, sys

SR = 44100
TAU = 2.0 * math.pi
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "assets", "sounds")
FALLBACK_FFMPEG = os.path.expandvars(
    r"%LOCALAPPDATA%\Overwolf\Extensions\*\*\obs\bin\64bit\ffmpeg.exe")


# ----------------------------------------------------------------- helpers
def db(x):
    return 20.0 * math.log10(x) if x > 0 else -999.0


def gain_db(d):
    return 10.0 ** (d / 20.0)


def zeros(sec):
    return [0.0] * int(round(sec * SR))


def blep(t, dt):
    if t < dt:
        t /= dt
        return t + t - t * t - 1.0
    if t > 1.0 - dt:
        t = (t - 1.0) / dt
        return t * t + t + t + 1.0
    return 0.0


class Osc:
    """PolyBLEP saw / pulse with a running phase (alias-reduced)."""

    def __init__(self, phase=0.0):
        self.p = phase

    def saw(self, f):
        dt = f / SR
        v = 2.0 * self.p - 1.0 - blep(self.p, dt)
        self.p = (self.p + dt) % 1.0
        return v


class SVF:
    """Topology-preserving (Zavalishin) state-variable filter. Cutoff may change
    every sample. Returns (low, band, high)."""

    def __init__(self):
        self.s1 = self.s2 = 0.0

    def tick(self, x, fc, q):
        g = math.tan(math.pi * min(fc, SR * 0.45) / SR)
        k = 1.0 / q
        h = (x - (g + k) * self.s1 - self.s2) / (1.0 + g * (g + k))
        b = g * h + self.s1
        self.s1 = g * h + b
        lo = g * b + self.s2
        self.s2 = g * b + lo
        return lo, b, h


def lp_coef(fc):
    return 1.0 - math.exp(-TAU * min(fc, SR * 0.45) / SR)


def lowpass(x, fc):
    a, y, out = lp_coef(fc), 0.0, []
    for v in x:
        y += a * (v - y)
        out.append(y)
    return out


def highpass(x, fc):
    return [a - b for a, b in zip(x, lowpass(x, fc))]


def svf_run(x, fc, q, mode):
    """Static or per-sample (callable(i)) cutoff SVF over a buffer."""
    f = SVF()
    idx = {"lp": 0, "bp": 1, "hp": 2}[mode]
    if callable(fc):
        return [f.tick(v, fc(i), q)[idx] for i, v in enumerate(x)]
    return [f.tick(v, fc, q)[idx] for v in x]


def scale(x, g):
    return [v * g for v in x]


def peak(x):
    return max(abs(v) for v in x)


def rms(x):
    return math.sqrt(sum(v * v for v in x) / len(x))


def norm_peak(x, target_db):
    return scale(x, gain_db(target_db) / peak(x))


def mix_into(buf, src, start, gain=1.0):
    n = len(buf)
    for i, v in enumerate(src):
        j = start + i
        if j >= n:
            break
        if j >= 0:
            buf[j] += v * gain


def fade_out_cos(x, sec):
    """Raised-cosine fade so the file ends on true zero."""
    n, m = len(x), int(sec * SR)
    for i in range(m):
        x[n - m + i] *= 0.5 + 0.5 * math.cos(math.pi * (i + 1) / m)
    return x


def smooth_random(rnd, n, rate_hz, lo, hi):
    """Slow irregular control signal: random targets every ~1/rate s, cosine
    interpolated, with jittered segment lengths."""
    out, cur = [], rnd.uniform(lo, hi)
    while len(out) < n:
        nxt = rnd.uniform(lo, hi)
        seg = max(8, int(SR / rate_hz * rnd.uniform(0.5, 1.5)))
        for i in range(seg):
            w = 0.5 - 0.5 * math.cos(math.pi * i / seg)
            out.append(cur + (nxt - cur) * w)
        cur = nxt
    return out[:n]


def saturate(x, drive):
    """tanh soft-clip, gain-compensated for small signals."""
    return [math.tanh(drive * v) / drive for v in x]


def dc_block(x, fc=18.0):
    return highpass(x, fc)


def room(x, rt60=0.8, pre_ms=10.0, damp=4500.0, er=(), wet=0.25, size=1.0, seed=7):
    """Small room: multi-tap early reflections (tap ms, gain) + 2 series
    allpass diffusers + 4-line Hadamard FDN with in-loop damping. Mono in/out,
    output length = input length (caller leaves room for the tail)."""
    n = len(x)
    rnd = random.Random(seed)
    pre = int(pre_ms * SR / 1000)
    # early reflections, each tap slightly darker than the dry sound
    erb = [0.0] * n
    for ms, g in er:
        d = int(ms * SR / 1000)
        for i in range(d, n):
            erb[i] += x[i - d] * g
    erb = lowpass(erb, damp * 1.3)
    # diffusion
    def allpass(sig, d, g):
        buf, out, k = [0.0] * d, [], 0
        for v in sig:
            bv = buf[k]
            w = v + g * bv
            out.append(bv - g * w)
            buf[k] = w
            k = (k + 1) % d
        return out
    src = [0.0] * n
    for i in range(pre, n):
        src[i] = x[i - pre] + 0.5 * erb[i - pre]
    src = allpass(allpass(src, int(142 * size) + 1, 0.6), int(379 * size) + 1, 0.6)
    lens = [int(L * size) + rnd.randint(0, 7) for L in (1117, 1381, 1607, 1949)]
    gs = [10.0 ** (-3.0 * L / (SR * rt60)) for L in lens]
    bufs = [[0.0] * L for L in lens]
    ptr = [0, 0, 0, 0]
    lp = [0.0] * 4
    a = lp_coef(damp)
    tail = [0.0] * n
    for i in range(n):
        o = []
        for j in range(4):
            v = bufs[j][ptr[j]]
            lp[j] += a * (v - lp[j])
            o.append(lp[j])
        tail[i] = (o[0] + o[1] + o[2] + o[3]) * 0.35
        s = src[i]
        h0, h1, h2, h3 = o[0] + o[1], o[0] - o[1], o[2] + o[3], o[2] - o[3]
        fb = ((h0 + h2) * 0.5, (h1 + h3) * 0.5, (h0 - h2) * 0.5, (h1 - h3) * 0.5)
        for j in range(4):
            bufs[j][ptr[j]] = s + fb[j] * gs[j]
            ptr[j] = (ptr[j] + 1) % lens[j]
    return [x[i] + wet * (erb[i] + tail[i]) for i in range(n)]


# ----------------------------------------------------------- 1. explosion
def make_explosion():
    """Barrel / car blast in a dockyard. Layers: broadband crack, saturated
    sub body with a fast downward sweep, band-passed 'crunch' noise with a
    falling, wobbling centre, crackle-modulated mid grit, long dark rumble with
    irregular swells, scattered metal/grit debris, then a warehouse-ish room."""
    rnd = random.Random(1337)
    dur = 2.3
    n = int(dur * SR)
    dry = [0.0] * n

    # (a) transient crack: 6 ms bright noise burst + one pressure pulse
    m = int(0.008 * SR)
    crack = [rnd.uniform(-1, 1) * math.exp(-i / SR / 0.0016) for i in range(m)]
    crack = highpass(crack, 900)
    for i in range(int(0.0025 * SR)):
        crack[i] += 0.9 * math.sin(math.pi * i / (0.0025 * SR))  # positive half-cycle
    mix_into(dry, crack, 0, 0.9)

    # (b) sub body: two detuned sines, 165 -> 38 Hz, saturated for harmonics
    p1 = p2 = 0.0
    body = []
    for i in range(int(1.4 * SR)):
        t = i / SR
        f = 38.0 + 127.0 * math.exp(-t / 0.055)
        p1 += TAU * f / SR
        p2 += TAU * f * 1.012 / SR
        env = min(1.0, t / 0.003) * (math.exp(-t / 0.32) * 0.85 + 0.15 * math.exp(-t / 0.9))
        body.append((math.sin(p1) + 0.6 * math.sin(p2 + 0.4)) * env)
    body = [math.tanh(2.6 * v) for v in body]          # 2nd/3rd harmonics
    body = lowpass(body, 900)
    mix_into(dry, body, 0, 0.5)

    # (c) crunch: white noise through two band-passes whose centres fall from
    #     ~2.6 kHz / 900 Hz with an irregular wobble; amplitude chopped by a
    #     crackle gate (random 3-14 ms grains) so it is gritty, not hiss
    L = int(1.1 * SR)
    wob = smooth_random(rnd, L, 9.0, 0.75, 1.3)
    gate, cur, k = [], 1.0, 0
    while len(gate) < L:
        seg = int(SR * rnd.uniform(0.003, 0.014))
        tgt = rnd.uniform(0.35, 1.0)
        for j in range(seg):
            cur += 0.02 * (tgt - cur)
            gate.append(cur)
    f1, f2 = SVF(), SVF()
    crunch = []
    for i in range(L):
        t = i / SR
        w = rnd.uniform(-1, 1)
        c1 = (420.0 + 2200.0 * math.exp(-t / 0.13)) * wob[i]
        c2 = (180.0 + 720.0 * math.exp(-t / 0.22)) * (2.05 - wob[i])
        b1 = f1.tick(w, c1, 1.4)[1]
        b2 = f2.tick(w, c2, 1.1)[1]
        env = min(1.0, t / 0.002) * math.exp(-t / 0.16) + 0.25 * math.exp(-t / 0.45) * min(1.0, t / 0.03)
        crunch.append((b1 * 1.1 + b2 * 1.3) * env * gate[i])
    crunch = [math.tanh(1.8 * v) for v in crunch]
    mix_into(dry, crunch, int(0.001 * SR), 0.95)

    # (d) rumble: brown noise, low-passed with a slowly closing cutoff, AM by
    #     an irregular 2-6 Hz swell, long decay
    am = smooth_random(rnd, n, 4.0, 0.35, 1.0)
    br, rum = 0.0, []
    flt = SVF()
    for i in range(n):
        t = i / SR
        br = 0.997 * br + rnd.uniform(-1, 1) * 0.06
        lo = flt.tick(br, 75.0 + 230.0 * math.exp(-t / 0.35), 0.8)[0]
        env = (1.0 - math.exp(-t / 0.05)) * math.exp(-t / 0.62)
        rum.append(lo * env * am[i])
    rg = 1.0 / max(1e-9, peak(rum))
    mix_into(dry, rum, 0, 0.45 * rg)

    # (e) debris: metal ticks (two inharmonic damped modes) and grit grains,
    #     density thinning out, random pitch/level; a few heavier clanks
    for g in range(64):
        t0 = 0.04 + 1.45 * (rnd.random() ** 2.0)
        amp = rnd.uniform(0.04, 0.13) * math.exp(-t0 / 0.6)
        if rnd.random() < 0.4:       # metal tick: short, with a 0.3 ms ramp (no full-band click)
            f0 = rnd.uniform(1800, 6000)
            r = rnd.choice((2.32, 2.76, 3.17))
            tau = rnd.uniform(0.003, 0.009)
            mm = int(tau * 6 * SR)
            ph = rnd.random() * TAU
            grain = [(math.sin(TAU * f0 * i / SR + ph) + 0.45 * math.sin(TAU * f0 * r * i / SR))
                     * math.exp(-i / SR / tau) * min(1.0, i / 13.0) for i in range(mm)]
        else:                        # grit / gravel grain
            mm = int(rnd.uniform(0.004, 0.02) * SR)
            fc = rnd.uniform(1200, 5500)
            grain = svf_run([rnd.uniform(-1, 1) for _ in range(mm)], fc, 2.0, "bp")
            grain = [v * 2.0 * math.exp(-i / SR / (mm / SR * 0.35)) * math.sin(math.pi * i / mm) ** 0.5
                     for i, v in enumerate(grain)]   # windowed: no cut-off click at the end
        mix_into(dry, grain, int(t0 * SR), amp)
    # a few heavier landing clanks: inharmonic modes + noise scrape, short ring
    for t0, f0, a in ((0.36, 640.0, 0.12), (0.74, 910.0, 0.08), (1.15, 520.0, 0.06)):
        tau = 0.03
        mm = int(tau * 6 * SR)
        scr = svf_run([rnd.uniform(-1, 1) for _ in range(mm)], f0 * 2.0, 3.0, "bp")
        clank = [(math.sin(TAU * f0 * i / SR) + 0.6 * math.sin(TAU * f0 * 2.76 * i / SR + 1.0)
                  + 0.3 * math.sin(TAU * f0 * 5.4 * i / SR) + 1.5 * scr[i])
                 * math.exp(-i / SR / tau) * min(1.0, i / 30.0) for i in range(mm)]
        mix_into(dry, clank, int(t0 * SR), a)

    # (f) sizzle: high crackle (3-9 kHz) burning off over ~0.6 s, keeps the
    #     upper spectrum alive under the body so it does not go dull instantly
    fz, sz, pops = SVF(), [], 0.0
    for i in range(int(0.9 * SR)):
        t = i / SR
        if rnd.random() < 0.004:
            pops = rnd.uniform(0.5, 1.0)
        pops *= 0.996
        hp = fz.tick(rnd.uniform(-1, 1), 4500.0, 0.8)[2]
        sz.append(hp * (0.25 + pops) * min(1.0, t / 0.01) * math.exp(-t / 0.22))
    mix_into(dry, sz, int(0.004 * SR), 0.22)

    # mix bus: gentle glue saturation, dockyard room, limiter, true-zero tail
    x = saturate(dry, 1.3)
    x = room(x, rt60=1.1, pre_ms=9.0, damp=3800.0, wet=0.32, size=1.25,
             er=((13, 0.45), (23, 0.32), (37, 0.28), (54, 0.2), (71, 0.14)), seed=11)
    x = dc_block(x)
    x = svf_run(x, 11000.0, 0.7, "lp")
    g = gain_db(-8.0) / rms50_lin(x)                    # level by loudest 50 ms
    x = [0.89 * math.tanh(v * g / 0.89) for v in x]    # soft ceiling for the crack
    fade_out_cos(x, 0.45)
    return norm_peak(x, -1.5)


def rms50_lin(x):
    w, acc, best = int(0.05 * SR), 0.0, 0.0
    for i, v in enumerate(x):
        acc += v * v
        if i >= w:
            acc -= x[i - w] * x[i - w]
        best = max(best, acc / w)
    return math.sqrt(best)


# ------------------------------------------------------------ 2. civilian
def brass_note(f, length, rnd, drop_cents=0.0, bright=2600.0):
    """Unison brass-ish stab: 5 detuned saws, pitch scoop at the attack, a
    filter 'blat' that opens then settles, optional pitch drop at the end."""
    m = int(length * SR)
    det = (-14.0, -6.0, 0.0, 7.0, 13.0)
    oscs = [Osc(rnd.random()) for _ in det]
    flt = SVF()
    out = []
    for i in range(m):
        t = i / SR
        scoop = -45.0 * math.exp(-t / 0.018)
        droop = drop_cents * max(0.0, (t - length * 0.45) / (length * 0.55)) ** 1.5
        base = f * 2.0 ** ((scoop + droop) / 1200.0)
        v = 0.0
        for o, c in zip(oscs, det):
            v += o.saw(base * 2.0 ** (c / 1200.0))
        v *= 0.22
        fc = 350.0 + bright * (1.0 - math.exp(-t / 0.012)) * (0.55 + 0.45 * math.exp(-t / 0.07))
        lo = flt.tick(v, fc, 1.1)[0]
        env = min(1.0, t / 0.007) * (0.7 + 0.3 * math.exp(-t / 0.06)) * min(1.0, (length - t) / 0.04)
        out.append(lo * env)
    return out


def make_civilian():
    """'Wrong!' stab: falling tritone (F#3 -> C3) on a detuned brass-like
    unison with a fifth-less 'sour' tritone partner, breathy attack chuff,
    tape-ish saturation, short room. Mid-register brass (centroid ~1 kHz) so
    it is neither the low 200 Hz thud of hit.ogg nor hurt.ogg's 250 Hz drop."""
    rnd = random.Random(424242)
    out = zeros(0.62)
    notes = ((0.000, 233.08, 0.17, 0.0, 1.0),     # Bb3
             (0.150, 164.81, 0.36, -70.0, 1.15))  # E3, sags at the end
    for st, f, ln, drop, lvl in notes:
        a = brass_note(f, ln, rnd, drop, bright=4200.0)
        b = brass_note(f * 1.4142, ln, rnd, drop, bright=3000.0)   # sour tritone partner
        seg = [a[i] + 0.42 * b[i] for i in range(len(a))]
        # breathy attack chuff (2 ms ramp so it is a puff, not a click)
        ch = svf_run([rnd.uniform(-1, 1) for _ in range(int(0.03 * SR))], 1600.0, 1.5, "bp")
        for i in range(len(ch)):
            ch[i] *= math.exp(-i / SR / 0.008) * min(1.0, i / 90.0) * 0.7
        mix_into(out, seg, int(st * SR), lvl)
        mix_into(out, ch, int(st * SR), lvl)
    # brass 'formant': resonant band around 1.1 kHz added back on top
    form = svf_run(out, 1100.0, 2.2, "bp")
    out = [v + 0.9 * f for v, f in zip(out, form)]
    x = saturate(out, 2.2)
    x = highpass(x, 140.0)
    x = svf_run(x, 6000.0, 0.7, "lp")
    x = room(x, rt60=0.45, pre_ms=5.0, damp=3500.0, wet=0.22, size=0.7,
             er=((7, 0.35), (13, 0.25), (21, 0.18)), seed=3)
    x = dc_block(x)
    fade_out_cos(x, 0.08)
    g = gain_db(-10.0) / rms50_lin(x)
    return norm_peak(scale(x, g), min(-1.5, db(peak(x) * g)))


# --------------------------------------------------------------- 3. clear
def fm_voice(f, length, rnd, decay, index=2.4, bell=0.35, level=1.0):
    """3 detuned 2-op FM voices (1:1 'pluck' that mellows as the index decays)
    plus a quiet 1:3.5 bell partial on the attack."""
    m = int(length * SR)
    out = [0.0] * m
    for c in (-7.0, 0.0, 6.0):
        fc = f * 2.0 ** (c / 1200.0)
        pc, pm, pb = rnd.random() * TAU, rnd.random() * TAU, 0.0
        for i in range(m):
            t = i / SR
            idx = 0.25 + index * math.exp(-t / 0.07)
            pm += TAU * fc / SR
            pb += TAU * fc * 3.5 / SR
            pc += TAU * fc / SR
            v = math.sin(pc + idx * math.sin(pm))
            v += bell * math.sin(pb + 1.2 * math.exp(-t / 0.02) * math.sin(pm)) * math.exp(-t / 0.09)
            env = min(1.0, t / 0.0025) * math.exp(-t / decay) * min(1.0, (length - t) / 0.03)
            out[i] += v * env * level / 3.0
    # pluck tick: band-limited (2.5-8 kHz), ramped, quiet
    m2 = int(0.005 * SR)
    tick = svf_run([rnd.uniform(-1, 1) for _ in range(m2)], 4500.0, 2.0, "bp")
    for i in range(m2):
        out[i] += tick[i] * 0.05 * level * math.sin(math.pi * i / m2)
    return out


def make_clear():
    """'Area secured' sting: G4-C5 pickup into a C5/E5/G5 + C6 resolution on
    detuned FM plucks with bell partials, a soft low C under the resolve, an
    airy shimmer (octave-up partials with slow beating) and a small room."""
    rnd = random.Random(2024)
    dur = 0.95
    out = zeros(dur)
    G4, C5, E5, G5, C6, C4 = 392.00, 523.25, 659.26, 783.99, 1046.50, 261.63
    for st, f, ln, dec, lv in ((0.000, G4, 0.20, 0.08, 0.75), (0.075, C5, 0.20, 0.08, 0.8)):
        mix_into(out, fm_voice(f, ln, rnd, dec, level=lv), int(st * SR))
    t_res = 0.15
    for f, lv, idx in ((C5, 0.45, 1.8), (E5, 0.5, 2.0), (G5, 0.55, 2.2), (C6, 0.85, 2.8)):
        mix_into(out, fm_voice(f, dur - t_res, rnd, 0.32, index=idx, level=lv), int(t_res * SR))
    # soft low C body
    low = [math.sin(TAU * C4 * i / SR) * min(1.0, i / 400.0) * math.exp(-i / SR / 0.25)
           for i in range(int((dur - t_res) * SR))]
    mix_into(out, low, int(t_res * SR), 0.15)
    # shimmer: C7/G7 partials with slow beating, swelling in after the resolve
    sh, m = [], int((dur - t_res) * SR)
    for i in range(m):
        t = i / SR
        env = (1.0 - math.exp(-t / 0.08)) * math.exp(-t / 0.3)
        v = (math.sin(TAU * 2093.0 * t) + math.sin(TAU * 2096.5 * t + 1.0)
             + 0.5 * math.sin(TAU * 3136.0 * t) + 0.5 * math.sin(TAU * 3140.0 * t + 2.0))
        sh.append(v * env)
    mix_into(out, sh, int((t_res + 0.02) * SR), 0.06)
    x = saturate(out, 1.4)
    x = highpass(x, 110.0)
    x = room(x, rt60=0.9, pre_ms=12.0, damp=6000.0, wet=0.3, size=0.85,
             er=((9, 0.3), (17, 0.22), (29, 0.15)), seed=5)
    x = dc_block(x)
    fade_out_cos(x, 0.2)
    g = gain_db(-11.5) / rms50_lin(x)
    return norm_peak(scale(x, g), min(-1.5, db(peak(x) * g)))


# ------------------------------------------------------- encode / measure
def find_ffmpeg():
    for c in (os.environ.get("RUSTCOP_FFMPEG"), os.environ.get("FFMPEG"), shutil.which("ffmpeg")):
        if c and os.path.isfile(c):
            return c
    hits = sorted(glob.glob(FALLBACK_FFMPEG))
    if hits:
        return hits[-1]
    sys.exit("No ffmpeg with libvorbis found. Set RUSTCOP_FFMPEG=<path to ffmpeg.exe>.")


def encode(ff, x, path):
    pcm = struct.pack("<%df" % len(x), *x)
    cmd = [ff, "-y", "-v", "error", "-f", "f32le", "-ar", str(SR), "-ac", "1", "-i", "-",
           "-c:a", "libvorbis", "-q:a", "6", "-map_metadata", "-1",
           "-fflags", "+bitexact", "-flags:a", "+bitexact", path]
    r = subprocess.run(cmd, input=pcm, capture_output=True)
    if r.returncode:
        sys.exit(r.stderr.decode(errors="replace"))


def decode(ff, path):
    r = subprocess.run([ff, "-v", "error", "-i", path, "-f", "f32le", "-ac", "1", "-ar", str(SR), "-"],
                       capture_output=True)
    if r.returncode:
        raise RuntimeError(r.stderr.decode(errors="replace"))
    return list(struct.unpack("<%df" % (len(r.stdout) // 4), r.stdout))


def fft_pow(seg):
    """Hann-windowed power spectrum (bins 1..N/2-1) via iterative radix-2 FFT."""
    N = len(seg)
    re = [seg[i] * (0.5 - 0.5 * math.cos(TAU * i / (N - 1))) for i in range(N)]
    im = [0.0] * N
    j = 0
    for i in range(1, N):
        bit = N >> 1
        while j & bit:
            j ^= bit
            bit >>= 1
        j |= bit
        if i < j:
            re[i], re[j] = re[j], re[i]
    size = 2
    while size <= N:
        half = size // 2
        wr, wi = math.cos(TAU / size), -math.sin(TAU / size)
        for s in range(0, N, size):
            cr, ci = 1.0, 0.0
            for k in range(s, s + half):
                tr = re[k + half] * cr - im[k + half] * ci
                ti = re[k + half] * ci + im[k + half] * cr
                re[k + half], im[k + half] = re[k] - tr, im[k] - ti
                re[k] += tr
                im[k] += ti
                cr, ci = cr * wr - ci * wi, cr * wi + ci * wr
        size *= 2
    return [re[k] * re[k] + im[k] * im[k] for k in range(1, N // 2)]


def centroid(x, start, N=2048):
    seg = x[start:start + N]
    seg = seg + [0.0] * (N - len(seg))
    P = fft_pow(seg)
    tot = sum(P)
    return sum((k + 1) * SR / N * p for k, p in enumerate(P)) / tot if tot > 1e-20 else 0.0


def low_fraction(x, cut=120.0, N=4096):
    lo = tot = 0.0
    for st in range(0, max(1, len(x) - N // 2), N // 2):
        seg = x[st:st + N]
        P = fft_pow(seg + [0.0] * (N - len(seg)))
        for k, p in enumerate(P):
            tot += p
            if (k + 1) * SR / N < cut:
                lo += p
    return lo / tot if tot else 0.0


def stats(x):
    n = len(x)
    pk, r = peak(x), rms(x)
    return dict(dur=n / SR, peak=db(pk), rms=db(r), rms50=db(rms50_lin(x)), crest=db(pk / r),
                c0=centroid(x, 0), c1=centroid(x, n // 2 - 1024), c2=centroid(x, int(n * 0.85) - 1024),
                low=low_fraction(x), dc=sum(x) / n, end=abs(x[-1]))


def build(ff, name, x):
    path = os.path.join(OUT, name + ".ogg")
    for _ in range(4):  # Vorbis can overshoot the PCM peak: re-encode until <= -1.2 dBFS
        encode(ff, x, path)
        pk = db(peak(decode(ff, path)))
        if pk <= -1.2:
            break
        x = scale(x, gain_db(-1.2 - pk - 0.2))
    return x


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--only", choices=["civilian", "explosion", "clear"])
    ap.add_argument("--verify", action="store_true", help="measure only, do not regenerate")
    a = ap.parse_args()
    ff = find_ffmpeg()
    makers = dict(civilian=make_civilian, explosion=make_explosion, clear=make_clear)
    names = [a.only] if a.only else list(makers)
    if not a.verify:
        for n in names:
            build(ff, n, makers[n]())
            print("wrote", os.path.join(OUT, n + ".ogg"))
    print("%-10s %6s %6s %6s %6s %6s %6s %6s %6s %5s %8s" % (
        "file", "dur s", "peak", "rms", "rms50", "crest", "cen0", "cenMid", "cenEnd", "<120", "dc"))
    for n in names + ["shot", "hit", "hurt"]:
        s = stats(decode(ff, os.path.join(OUT, n + ".ogg")))
        print("%-10s %6.3f %6.1f %6.1f %6.1f %6.1f %6.0f %6.0f %6.0f %5.2f %8.1e" % (
            n, s["dur"], s["peak"], s["rms"], s["rms50"], s["crest"], s["c0"], s["c1"], s["c2"],
            s["low"], s["dc"]))


if __name__ == "__main__":
    main()
