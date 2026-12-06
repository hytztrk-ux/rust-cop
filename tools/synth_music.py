#!/usr/bin/env python3
"""Rust Cop - gameplay music (assets/sounds/music.ogg), deterministic, stdlib only.

    python tools/synth_music.py            # render + encode + verify (takes a few minutes)
    python tools/synth_music.py --verify   # only measure the existing music.ogg

E minor, 150 BPM, 32 bars (51.2 s), seamless loop (exact 32 * 70560 samples,
reverb / delay / note tails wrapped into the start). 44.1 kHz stereo Vorbis.
Fixed seeds and +bitexact encoding -> byte-identical output on every run.

ffmpeg lookup (same as synth_sounds.py): $RUSTCOP_FFMPEG, $FFMPEG, PATH, then
the OBS/Overwolf copy on the dev machine.

Form (bar numbers 1-based):
  1-4   intro    four-on-floor kick, offbeat hats, bass riff with filter opening,
                 snare + stabs from bar 3, snare pickup into
  5-12  A        main hook on lead, full groove, syncopated stabs, tom fill bar 12
  13-16 B1       half-time drums + ride, pads, pushed bass, warmer counter-melody
  17-20 B2       back to full time with ride, stabs return, tom fill bar 20
  21-24 break    kick on 1, pad + filtered long bass + ping-pong arp, snare roll bar 24
  25-28 A2       hook again with a diatonic harmony, open hats, arp under
  29-31 build    four-on-floor, snare 8ths -> 16ths, noise riser, stabs on beats
  32    fill     tom fill on B (dominant) back into bar 1
"""
import argparse, glob, hashlib, math, os, random, shutil, struct, subprocess, sys
from array import array

SR = 44100
TAU = 2.0 * math.pi
BPM = 150
BAR = SR * 240 // BPM          # 70560 samples, exact
S16 = BAR // 16                # 4410 samples per 16th, exact
HAAS = int(0.011 * SR)         # right-channel offset for stabs / pads (width)
BARS = 32
N = BAR * BARS                 # 2257920 samples = 51.2 s
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "assets", "sounds", "music.ogg")
FALLBACK_FFMPEG = os.path.expandvars(
    r"%LOCALAPPDATA%\Overwolf\Extensions\*\*\obs\bin\64bit\ffmpeg.exe")


# ----------------------------------------------------------------- basics
def zeros(n):
    return array('d', bytes(8 * n))


def hz(m):
    return 440.0 * 2.0 ** ((m - 69) / 12.0)


def db(x):
    return 20.0 * math.log10(x) if x > 0 else -999.0


def rms(x):
    return math.sqrt(sum(v * v for v in x) / len(x))


def noise(rnd, n):
    r = rnd.random
    return array('d', [r() * 2.0 - 1.0 for _ in range(n)])


def add(dst, src, pos, g=1.0):
    """Mix src into dst at pos, wrapping around the loop end."""
    n, m = len(dst), len(src)
    pos %= n
    k = 0
    while k < m:
        cnt = min(m - k, n - pos)
        seg = dst[pos:pos + cnt]
        dst[pos:pos + cnt] = array('d', [a + g * b for a, b in zip(seg, src[k:k + cnt])])
        k += cnt
        pos = 0


def svf(x, fc, k, mode):
    """Static TPT state-variable filter; k = 1/Q."""
    g = math.tan(math.pi * min(fc, 0.45 * SR) / SR)
    a1 = 1.0 / (1.0 + g * (g + k)); a2 = g * a1; a3 = g * a2
    ic1 = ic2 = 0.0
    out = array('d', x)
    for i, v in enumerate(x):
        v3 = v - ic2
        v1 = a1 * ic1 + a2 * v3
        v2 = ic2 + a2 * ic1 + a3 * v3
        ic1 = v1 + v1 - ic1
        ic2 = v2 + v2 - ic2
        out[i] = v2 if mode == 0 else (v1 if mode == 1 else v - k * v1 - v2)
    return out


LP, BP, HP = 0, 1, 2


def fade_tail(x, sec=0.01):
    m = min(len(x), int(sec * SR))
    for i in range(m):
        x[len(x) - 1 - i] *= i / m
    return x


# --------------------------------------------------------- generic voice
def voice(f, n_on, rel, det=(0.0,), att=0.003, dec=0.2, sus=0.7, rel_t=0.05,
          fc=800.0, fenv=2000.0, fdec=0.1, k=1.0, drive=0.0, sub=0.0, seed=0):
    """Detuned polyBLEP saws -> resonant LP with envelope -> optional drive."""
    rnd = random.Random(seed)
    n = n_on + rel
    out = zeros(n)
    dts = [f * 2.0 ** (c / 1200.0) / SR for c in det]
    phs = [rnd.random() for _ in det]
    no = len(det)
    inv = 1.0 / no
    sdt = f / SR
    sph = rnd.random()
    na = max(1, int(att * SR))
    kd = math.exp(-1.0 / (dec * SR))
    kr = math.exp(-1.0 / (rel_t * SR))
    kf = math.exp(-16.0 / (fdec * SR))
    dn = math.tanh(drive) if drive else 1.0
    d = 1.0 - sus
    fe = 1.0
    e = 0.0
    ic1 = ic2 = 0.0
    a1 = a2 = a3 = 0.0
    rng = range(no)
    sn = math.sin
    for i in range(n):
        if (i & 15) == 0:
            c = fc + fenv * fe
            fe *= kf
            if c > 18000.0:
                c = 18000.0
            g = math.tan(math.pi * c / SR)
            a1 = 1.0 / (1.0 + g * (g + k)); a2 = g * a1; a3 = g * a2
        if i < na:
            e = (i + 1) / na
        elif i < n_on:
            d *= kd
            e = sus + d
        else:
            e *= kr
        s = 0.0
        for j in rng:
            dt = dts[j]
            p = phs[j] + dt
            if p >= 1.0:
                p -= 1.0
            phs[j] = p
            v = p + p - 1.0
            if p < dt:
                t = p / dt
                v -= t + t - t * t - 1.0
            elif p > 1.0 - dt:
                t = (p - 1.0) / dt
                v -= t * t + t + t + 1.0
            s += v
        s *= inv
        if sub:
            sph += sdt
            if sph >= 1.0:
                sph -= 1.0
            s += sub * sn(TAU * sph)
        v3 = s - ic2
        v1 = a1 * ic1 + a2 * v3
        v2 = ic2 + a2 * ic1 + a3 * v3
        ic1 = v1 + v1 - ic1
        ic2 = v2 + v2 - ic2
        y = v2
        if drive:
            y = math.tanh(drive * y) / dn
        out[i] = y * e
    return fade_tail(out, 0.004)


# ------------------------------------------------------------------ drums
def make_kick(rnd):
    n = int(0.45 * SR)
    out = zeros(n)
    ph = 0.0
    th = math.tanh(1.7)
    for i in range(n):
        t = i / SR
        f = 44.0 + 120.0 * math.exp(-t / 0.03) + 220.0 * math.exp(-t / 0.004)
        ph += f / SR
        a = math.exp(-t / 0.14) * min(1.0, i / 22.0)
        out[i] = a * math.tanh(1.7 * math.sin(TAU * ph)) / th
    click = svf(noise(rnd, int(0.006 * SR)), 2500.0, 1.0, HP)
    for i, v in enumerate(click):
        out[i] += 0.45 * v * math.exp(-i / (0.0015 * SR))
    return fade_tail(out, 0.06)


def make_snare(rnd):
    n = int(0.36 * SR)
    nz = noise(rnd, n)
    wire = svf(svf(nz, 1700.0, 0.9, HP), 9000.0, 1.2, LP)
    clapn = svf(nz, 1300.0, 1.6, BP)
    out = zeros(n)
    p1 = p2 = 0.0
    for i in range(n):
        t = i / SR
        p1 += (178.0 + 70.0 * math.exp(-t / 0.012)) / SR
        p2 += (329.0 + 40.0 * math.exp(-t / 0.01)) / SR
        body = 0.8 * math.sin(TAU * p1) * math.exp(-t / 0.075) + 0.35 * math.sin(TAU * p2) * math.exp(-t / 0.045)
        w = wire[i] * (0.85 * math.exp(-t / 0.13) + 0.7 * math.exp(-t / 0.015))
        c = 0.0
        for o, tau in ((0.0, 0.004), (0.009, 0.004), (0.018, 0.035)):
            if t >= o:
                c += math.exp(-(t - o) / tau)
        out[i] = body * min(1.0, i / 30.0) + w + 0.5 * clapn[i] * c
    return fade_tail(out, 0.05)


METAL = (205.3, 304.4, 369.6, 522.7, 540.0, 800.0)


def metal(rnd, n, mult):
    dts = [f * mult / SR for f in METAL]
    phs = [rnd.random() for _ in METAL]
    out = zeros(n)
    for i in range(n):
        s = 0.0
        for j in range(6):
            p = phs[j] + dts[j]
            p -= int(p)
            phs[j] = p
            s += 1.0 if p < 0.5 else -1.0
        out[i] = s / 6.0
    return out


def make_hat(rnd, open_):
    n = int((0.5 if open_ else 0.1) * SR)
    m = metal(rnd, n, 1.0 + 0.6 * rnd.random() + 1.0)
    nz = noise(rnd, n)
    x = array('d', [0.6 * a + 0.55 * b for a, b in zip(m, nz)])
    x = svf(svf(x, 6800.0, 0.9, HP), 6800.0, 0.9, HP)
    tau = (0.2 + 0.08 * rnd.random()) if open_ else (0.018 + 0.01 * rnd.random())
    for i in range(n):
        x[i] *= math.exp(-i / (tau * SR)) * min(1.0, i / 20.0)
    return fade_tail(x, 0.02)


def make_cymbal(rnd, mult, hp, tau1, tau2, sec):
    n = int(sec * SR)
    m = metal(rnd, n, mult)
    nz = noise(rnd, n)
    x = array('d', [0.5 * a + 0.6 * b for a, b in zip(m, nz)])
    x = svf(svf(x, hp, 0.8, HP), hp, 0.8, HP)
    for i in range(n):
        t = i / SR
        x[i] *= (0.6 * math.exp(-t / tau1) + 0.4 * math.exp(-t / tau2)) * min(1.0, i / 40.0)
    return fade_tail(x, 0.2)


def make_tom(rnd, f0):
    n = int(0.5 * SR)
    out = zeros(n)
    ph = 0.0
    nz = svf(noise(rnd, n), 3000.0, 1.0, BP)
    for i in range(n):
        t = i / SR
        ph += f0 * (1.0 + 0.7 * math.exp(-t / 0.035)) / SR
        out[i] = math.tanh(1.4 * math.sin(TAU * ph)) * math.exp(-t / 0.2) * min(1.0, i / 20.0) \
            + 0.25 * nz[i] * math.exp(-t / 0.02)
    return fade_tail(out, 0.05)


# ------------------------------------------------------------------- lead
def lead_line(notes, total, bright=1.0, seed=1, vrate=5.5, vdepth=0.010,
              det=(-11.0, 6.0, -6.0, 11.0)):
    """Mono-legato stereo lead: 2 detuned saws per side, resonant LP with env,
    portamento on slurred notes, vibrato fading in after ~0.2 s."""
    rnd = random.Random(seed)
    L, R = zeros(total), zeros(total)
    m0, m1, m2, m3 = [2.0 ** (c / 1200.0) for c in det]
    p0, p1, p2, p3 = [rnd.random() for _ in range(4)]
    sus = 0.78
    kd = math.exp(-1.0 / (0.3 * SR))
    kr = math.exp(-1.0 / (0.05 * SR))
    kf = math.exp(-32.0 / (0.22 * SR))
    gk = math.exp(-32.0 / (0.03 * SR))
    rel_n = int(0.3 * SR)
    na = int(0.006 * SR)
    k = 1.1
    fcur = None
    e = fe = amp = 0.0
    d = 1.0 - sus
    l1 = l2 = r1 = r2 = 0.0
    a1 = a2 = a3 = 0.0
    d0 = d1 = d2 = d3 = 0.0
    notes = sorted(notes)
    for ni, (s0, n_on, midi, vel) in enumerate(notes):
        nxt = notes[ni + 1][0] if ni + 1 < len(notes) else None
        leg_prev = ni > 0 and s0 - (notes[ni - 1][0] + notes[ni - 1][1]) <= 2
        leg_next = nxt is not None and nxt - (s0 + n_on) <= 2
        end = s0 + n_on if leg_next else s0 + n_on + rel_n
        if nxt is not None and end > nxt:
            end = nxt
        end = min(end, total)
        ft = hz(midi)
        attack = fcur is None or not leg_prev
        if attack:
            fcur = ft
            fe = 1.0
            d = 1.0 - sus
        else:
            fe = max(fe, 0.5)
        e0 = e
        for i in range(s0, end):
            r = i - s0
            if (r & 31) == 0:
                fcur = ft + (fcur - ft) * gk
                tn = r / SR
                dep = 0.0 if tn < 0.2 else vdepth * min(1.0, (tn - 0.2) / 0.35)
                f = fcur * (1.0 + dep * math.sin(TAU * vrate * i / SR))
                d0 = f * m0 / SR; d1 = f * m1 / SR; d2 = f * m2 / SR; d3 = f * m3 / SR
                c = (1300.0 + 3200.0 * fe) * bright + 1.2 * f
                fe *= kf
                g = math.tan(math.pi * c / SR)
                a1 = 1.0 / (1.0 + g * (g + k)); a2 = g * a1; a3 = g * a2
            if r < n_on:
                if attack and r < na:
                    e = e0 + (1.0 - e0) * (r + 1) / na
                else:
                    d *= kd
                    e = sus + d
            else:
                e *= kr
            amp += (vel - amp) * 0.003
            # four polyBLEP saws
            p0 += d0
            if p0 >= 1.0: p0 -= 1.0
            v0 = p0 + p0 - 1.0
            if p0 < d0: t = p0 / d0; v0 -= t + t - t * t - 1.0
            elif p0 > 1.0 - d0: t = (p0 - 1.0) / d0; v0 -= t * t + t + t + 1.0
            p1 += d1
            if p1 >= 1.0: p1 -= 1.0
            v1 = p1 + p1 - 1.0
            if p1 < d1: t = p1 / d1; v1 -= t + t - t * t - 1.0
            elif p1 > 1.0 - d1: t = (p1 - 1.0) / d1; v1 -= t * t + t + t + 1.0
            p2 += d2
            if p2 >= 1.0: p2 -= 1.0
            v2 = p2 + p2 - 1.0
            if p2 < d2: t = p2 / d2; v2 -= t + t - t * t - 1.0
            elif p2 > 1.0 - d2: t = (p2 - 1.0) / d2; v2 -= t * t + t + t + 1.0
            p3 += d3
            if p3 >= 1.0: p3 -= 1.0
            v3 = p3 + p3 - 1.0
            if p3 < d3: t = p3 / d3; v3 -= t + t - t * t - 1.0
            elif p3 > 1.0 - d3: t = (p3 - 1.0) / d3; v3 -= t * t + t + t + 1.0
            x = (v0 + v1) * 0.5 - l2
            b1 = a1 * l1 + a2 * x
            b2 = l2 + a2 * l1 + a3 * x
            l1 = b1 + b1 - l1; l2 = b2 + b2 - l2
            y = (v2 + v3) * 0.5 - r2
            c1 = a1 * r1 + a2 * y
            c2 = r2 + a2 * r1 + a3 * y
            r1 = c1 + c1 - r1; r2 = c2 + c2 - r2
            gg = e * amp
            L[i] += b2 * gg
            R[i] += c2 * gg
    return L, R


SCALE = [4, 6, 7, 9, 11, 0, 2]   # E natural minor pitch classes


def third_below(m):
    if m % 12 not in SCALE:
        m -= 1
    idx = SCALE.index(m % 12)
    return m - (m % 12 - SCALE[(idx - 2) % 7]) % 12


# ------------------------------------------------------------- score data
#        bass root, stab voicing, pad voicing, major?
CH = {'Em': (40, (55, 59, 64), (52, 59, 64, 67), False),
      'C': (36, (55, 60, 64), (48, 55, 64, 67), True),
      'D': (38, (57, 62, 66), (50, 57, 62, 66), True),
      'B': (35, (54, 59, 63), (47, 54, 63, 66), True),
      'Bm': (35, (54, 59, 62), (47, 54, 62, 66), False)}
PROG = ['Em', 'Em', 'C', 'D',
        'Em', 'Em', 'C', 'D', 'Em', 'Em', 'C', 'B',
        'C', 'D', 'Bm', 'Em', 'C', 'D', 'B', 'B',
        'Em', 'Em', 'C', 'B',
        'Em', 'Em', 'C', 'D',
        'C', 'D', 'B', 'B']


def sec(b):
    return ('I' if b < 4 else 'A' if b < 12 else 'B1' if b < 16 else 'B2' if b < 20 else
            'D' if b < 24 else 'A2' if b < 28 else 'U' if b < 31 else 'F')


# bass patterns: (16th step, length in 16ths, interval or 'A' = approach to next root, velocity)
BASS_A1 = [(0, 2, 0, 1.0), (2, 1, 0, .55), (3, 1, 12, .85), (4, 2, 0, .9), (6, 1, 10, .8), (7, 1, 12, .6),
           (8, 2, 0, 1.0), (10, 1, 0, .55), (11, 1, 12, .85), (12, 2, 7, .9), (14, 1, 10, .8), (15, 1, 12, .7)]
BASS_A2 = [(0, 2, 0, 1.0), (2, 1, 0, .55), (3, 1, 12, .85), (4, 2, 0, .9), (6, 2, 3, .85), (8, 1, 5, .8),
           (9, 1, 6, .75), (10, 2, 7, .9), (12, 2, 10, .85), (14, 1, 7, .8), (15, 1, 'A', .8)]
BASS_MAJ = [(0, 2, 0, 1.0), (2, 1, 0, .55), (3, 1, 12, .85), (4, 2, 0, .9), (6, 1, 7, .8), (7, 1, 12, .6),
            (8, 2, 0, 1.0), (10, 1, 12, .8), (11, 1, 0, .55), (12, 2, 7, .9), (14, 1, 4, .8), (15, 1, 'A', .8)]
BASS_B = [(0, 3, 0, 1.0), (3, 3, 0, .85), (6, 2, 12, .8), (8, 2, 0, .9), (10, 3, 7, .85), (13, 1, 12, .6),
          (14, 1, 7, .75), (15, 1, 'A', .8)]
BASS_D = [(0, 12, 0, .85), (12, 2, 7, .6), (14, 2, 'A', .65)]
BASS_U = [(s, 2, 12 if s in (6, 14) else 0, .75 + .015 * s) for s in range(0, 16, 2)]
BASS_F = [(0, 3, 0, 1.0), (4, 2, 12, .9), (7, 1, 0, .8), (15, 1, 'A', .9)]

# lead phrases: (16th step, length in 16ths, midi, velocity); notes <= half a 16th slur into the next
H1 = [(0, 3, 71, 1.0), (3, 1, 71, .7), (4, 1.5, 74, .9), (5.5, .5, 75, .7), (6, 4, 76, 1.0), (10, 2, 74, .85),
      (12, 2, 71, .85), (14, 2, 67, .8)]
H2 = [(0, 3, 69, .9), (3, 3, 71, .9), (6, 2, 67, .8), (8, 5, 64, 1.0), (13, 1, 62, .7), (14, 2, 64, .8)]
H2b = [(0, 3, 69, .9), (3, 3, 71, .9), (6, 2, 74, .85), (7.5, .5, 75, .7), (8, 6, 76, 1.0), (14, 2, 74, .8)]
H3 = [(0, 3, 64, .9), (3, 1, 67, .8), (4, 2, 72, 1.0), (6, 4, 71, .9), (10, 2, 72, .85), (11.5, .5, 74, .7),
      (12, 4, 76, 1.0)]
H4 = [(0, 5, 74, 1.0), (5, 1, 76, .7), (6, 2, 74, .85), (8, 2, 72, .85), (10, 2, 71, .85), (12, 4, 66, .9)]
H4b = [(0, 3, 71, .9), (3, 1, 75, .8), (4, 4, 78, 1.0), (8, 2, 75, .85), (10, 2, 71, .85), (12, 4, 75, .9)]
BL = [[(0, 6, 76, 1.0), (6, 2, 74, .8), (8, 4, 72, .9), (12, 4, 67, .85)],
      [(0, 10, 69, .95), (10, 2, 71, .8), (12, 2, 72, .8), (14, 2, 74, .85)],
      [(0, 6, 74, .95), (6, 2, 73, .8), (8, 8, 71, .9)],
      [(0, 3, 76, 1.0), (3, 9, 79, 1.0), (12, 2, 78, .8), (14, 2, 76, .8)],
      [(0, 6, 76, 1.0), (6, 2, 72, .8), (8, 8, 76, .9)],
      [(0, 6, 78, 1.0), (6, 2, 76, .8), (8, 8, 74, .9)],
      [(0, 6, 75, 1.0), (6, 2, 71, .8), (8, 8, 78, .95)],
      [(0, 8, 75, .9), (8, 8, 71, .85)]]
LEAD = {4: H1, 5: H2, 6: H3, 7: H4, 8: H1, 9: H2b, 10: H3, 11: H4b,
        24: H1, 25: H2b, 26: H3, 27: H4,
        28: [(0, 16, 76, .9)], 29: [(0, 16, 78, .95)], 30: [(0, 8, 75, 1.0), (8, 8, 78, 1.0)]}
for _i, _p in enumerate(BL):
    LEAD[12 + _i] = _p

STAB_A = [(3, 1.5, .9), (6, 1.5, .8), (11, 1.5, .9), (14, 1.5, .75)]
STAB_B2 = [(0, 2, .8), (6, 1.5, .7), (10, 1.5, .7)]
STAB_U = [(0, 1.5, .8), (4, 1.5, .85), (8, 1.5, .9), (12, 1.5, .95)]


# ---------------------------------------------------------------- effects
def reverb(x, ret):
    """Freeverb-style: 4 damped combs + 2 allpasses per side, 15 ms pre-delay.
    The last 3 s of the loop are run first so the tail wraps into bar 1."""
    P = 3 * SR
    pre = int(0.015 * SR)
    inp = x[len(x) - P - pre:] + x[:len(x) - pre]
    outs = []
    for sp in (0, 23):
        combs = [1116 + sp, 1188 + sp, 1277 + sp, 1356 + sp]
        aps = [556 + sp, 441 + sp]
        c0, c1, c2, c3 = [zeros(c) for c in combs]
        n0, n1, n2, n3 = combs
        A0, A1 = zeros(aps[0]), zeros(aps[1])
        m0, m1 = aps
        i0 = i1 = i2 = i3 = j0 = j1 = 0
        f0 = f1 = f2 = f3 = 0.0
        fb, damp = 0.84, 0.25
        dm = 1.0 - damp
        out = zeros(len(inp))
        for i, v in enumerate(inp):
            y0 = c0[i0]; f0 = y0 * dm + f0 * damp; c0[i0] = v + f0 * fb
            i0 += 1
            if i0 == n0: i0 = 0
            y1 = c1[i1]; f1 = y1 * dm + f1 * damp; c1[i1] = v + f1 * fb
            i1 += 1
            if i1 == n1: i1 = 0
            y2 = c2[i2]; f2 = y2 * dm + f2 * damp; c2[i2] = v + f2 * fb
            i2 += 1
            if i2 == n2: i2 = 0
            y3 = c3[i3]; f3 = y3 * dm + f3 * damp; c3[i3] = v + f3 * fb
            i3 += 1
            if i3 == n3: i3 = 0
            s = y0 + y1 + y2 + y3
            b = A0[j0]; o = b - s; A0[j0] = s + b * 0.5
            j0 += 1
            if j0 == m0: j0 = 0
            b = A1[j1]; o2 = b - o; A1[j1] = o + b * 0.5
            j1 += 1
            if j1 == m1: j1 = 0
            out[i] = o2
        outs.append(out[P:])
    g = ret * rms(x) / max(1e-9, math.sqrt((rms(outs[0]) ** 2 + rms(outs[1]) ** 2) / 2))
    return [array('d', [v * g for v in o]) for o in outs]


def pingpong(x, ret, dly=3 * S16, fb=0.42):
    """Tempo-synced (dotted 8th) ping-pong delay, HP 300 Hz in, LP 3.5 kHz in loop."""
    P = 4 * SR
    inp = svf(x[len(x) - P:] + x, 300.0, 0.8, HP)
    bl, br = zeros(dly), zeros(dly)
    a = 1.0 - math.exp(-TAU * 3500.0 / SR)
    zl = zr = 0.0
    j = 0
    oL, oR = zeros(len(inp)), zeros(len(inp))
    for i, v in enumerate(inp):
        yl = bl[j]; yr = br[j]
        zl += a * (yl - zl); zr += a * (yr - zr)
        bl[j] = v + fb * zr
        br[j] = fb * zl
        oL[i] = zl; oR[i] = zr
        j += 1
        if j == dly: j = 0
    oL, oR = oL[P:], oR[P:]
    g = ret * rms(x) / max(1e-9, math.sqrt((rms(oL) ** 2 + rms(oR) ** 2) / 2))
    return array('d', [v * g for v in oL]), array('d', [v * g for v in oR])


def dc_block(x, fc=20.0):
    P = SR
    a = math.exp(-TAU * fc / SR)
    inp = x[len(x) - P:] + x
    out = zeros(len(inp))
    px = py = 0.0
    for i, v in enumerate(inp):
        py = v - px + a * py
        px = v
        out[i] = py
    return out[P:]


def limiter(L, R, ceil, la=88, rel_s=0.08):
    """Look-ahead peak limiter (linear 2 ms attack ramp, linear release), loop-wrapped."""
    n = len(L)
    tg = array('d', [1.0 if m <= ceil else ceil / m for m in (max(abs(a), abs(b)) for a, b in zip(L, R))])
    h = array('d', tg)
    up = 1.0 / la
    cur = 1.0
    for _ in range(2):
        for i in range(n - 1, -1, -1):
            cur += up
            t = tg[i]
            if t < cur:
                cur = t
            if cur < h[i]:
                h[i] = cur
    rel = 1.0 / (rel_s * SR)
    cur = 1.0
    for _ in range(2):
        for i in range(n):
            cur += rel
            if h[i] < cur:
                cur = h[i]
            h[i] = cur
    return (array('d', [max(-ceil, min(ceil, a * g)) for a, g in zip(L, h)]),
            array('d', [max(-ceil, min(ceil, b * g)) for b, g in zip(R, h)]))


# ------------------------------------------------------------ arrangement
def render():
    rnd = random.Random(19971)
    kick = make_kick(random.Random(1))
    snares = [make_snare(random.Random(10 + i)) for i in range(3)]
    hats_c = [make_hat(random.Random(20 + i), False) for i in range(4)]
    hats_o = [make_hat(random.Random(30 + i), True) for i in range(2)]
    crashL = make_cymbal(random.Random(40), 2.3, 3500.0, 0.5, 1.4, 2.6)
    crashR = make_cymbal(random.Random(41), 2.35, 3500.0, 0.5, 1.4, 2.6)
    ride = make_cymbal(random.Random(42), 3.1, 5000.0, 0.25, 0.7, 1.0)
    toms = [make_tom(random.Random(50 + i), f) for i, f in enumerate((165.0, 125.0, 95.0, 72.0))]
    print("drums rendered", flush=True)

    dC, dL, dR = zeros(N), zeros(N), zeros(N)          # drums (centre + panned)
    bass = zeros(N)
    mL, mR = zeros(N), zeros(N)                         # stabs / pads / arp (ducked)
    rev, dly = zeros(N), zeros(N)                       # effect sends (mono)
    kicks = []

    def at(b, st):
        return b * BAR + int(round(st * S16))

    def hum(st):  # hats / ghosts: light swing on odd 16ths + timing jitter
        return (int(0.05 * S16) if int(st) % 2 else 0) + int(rnd.gauss(0.0, 0.0012 * SR))

    def k_(b, st, v=1.0):
        add(dC, kick, at(b, st), 0.62 * v)
        kicks.append(at(b, st))

    def sn(b, st, v=1.0, ghost=False):
        p = at(b, st) + (hum(st) if ghost else 0)
        s = snares[rnd.randrange(3)]
        add(dC, s, p, 0.6 * v)
        add(rev, s, p, 0.22 * v)

    def hat(b, st, v, open_=False):
        p = at(b, st) + hum(st)
        h = (hats_o if open_ else hats_c)[rnd.randrange(2 if open_ else 4)]
        g = (0.22 if open_ else 0.28) * v * rnd.uniform(0.82, 1.0)
        add(dL, h, p, g * 0.7); add(dR, h, p, g * 1.3)
        add(rev, h, p, 0.03 * g)

    def rd(b, st, v):
        p = at(b, st) + hum(st)
        add(dL, ride, p, 0.15 * v * 1.3); add(dR, ride, p, 0.15 * v * 0.7)

    def crash(b):
        add(dL, crashL, at(b, 0), 0.26); add(dR, crashR, at(b, 0), 0.26)
        add(rev, crashL, at(b, 0), 0.05)

    def tom(b, st, i, v=1.0):
        pan = (0.7, 0.85, 1.15, 1.3)[i]
        add(dL, toms[i], at(b, st), 0.42 * v * (2.0 - pan)); add(dR, toms[i], at(b, st), 0.42 * v * pan)
        add(rev, toms[i], at(b, st), 0.15 * v)

    bass_cache, stab_cache, pad_cache, arp_cache = {}, {}, {}, {}

    def bass_note(b, st, ln, midi, vel, bright, gain=1.0):
        n_on = int(ln * S16 * (0.82 if ln <= 2 else 0.95))
        key = (midi, n_on, round(vel, 2), round(bright, 2))
        if key not in bass_cache:
            bass_cache[key] = voice(hz(midi), n_on, int(0.06 * SR), det=(0.0, 9.0), att=0.002, dec=0.25,
                                    sus=0.75, rel_t=0.02, fc=110.0 + hz(midi), fenv=2600.0 * bright * vel,
                                    fdec=0.085, k=0.55, drive=1.8, sub=0.3, seed=midi)
        add(bass, bass_cache[key], at(b, st), 0.29 * vel * gain)

    def stab(b, st, ln, chord, vel, bright, gain=1.0):
        key = (chord, ln, round(bright, 2))
        if key not in stab_cache:
            n_on = int(ln * S16 * 0.8)
            sl, sr = zeros(n_on + int(0.3 * SR)), zeros(n_on + int(0.3 * SR))
            for j, m in enumerate(CH[chord][1]):
                for side, dt in ((sl, (-13.0, 2.0)), (sr, (-2.0, 13.0))):
                    v = voice(hz(m), n_on, int(0.3 * SR), det=dt, att=0.003, dec=0.12, sus=0.35, rel_t=0.06,
                              fc=600.0, fenv=3800.0 * bright, fdec=0.09, k=0.9, seed=m * 3 + len(dt) + j)
                    add(side, v, 0, 1.0 / 3.0)
            stab_cache[key] = (sl, sr)
        sl, sr = stab_cache[key]
        p = at(b, st)
        add(mL, sl, p, 0.3 * vel * gain); add(mR, sr, p + HAAS, 0.3 * vel * gain)
        add(rev, sl, p, 0.1 * vel * gain); add(dly, sr, p, 0.06 * vel * gain)

    def pad(b, chord, gain):
        if chord not in pad_cache:
            sl, sr = zeros(BAR + int(0.6 * SR)), zeros(BAR + int(0.6 * SR))
            for j, m in enumerate(CH[chord][2]):
                for side, dt in ((sl, (-9.0, 5.0)), (sr, (-5.0, 9.0))):
                    v = voice(hz(m), BAR, int(0.6 * SR), det=dt, att=0.35, dec=1.0, sus=1.0, rel_t=0.2,
                              fc=700.0, fenv=900.0, fdec=1.5, k=1.2, seed=m * 7 + j + len(side))
                    add(side, v, 0, 0.25)
            pad_cache[chord] = (sl, sr)
        sl, sr = pad_cache[chord]
        add(mL, sl, at(b, 0), 0.2 * gain); add(mR, sr, at(b, 0) + 2 * HAAS, 0.2 * gain)
        add(rev, sl, at(b, 0), 0.05 * gain); add(rev, sr, at(b, 0), 0.05 * gain)

    def arp(b, chord, gain):
        tones = [m + 12 for m in CH[chord][2]]
        order = [0, 1, 2, 3, 2, 1, 2, 3]
        for st in range(16):
            m = tones[order[st % 8]] + (12 if st in (7, 15) else 0)
            if m not in arp_cache:
                arp_cache[m] = voice(hz(m), S16, int(0.15 * SR), det=(0.0, 7.0), att=0.001, dec=0.1, sus=0.0,
                                     rel_t=0.03, fc=500.0, fenv=4200.0, fdec=0.07, k=0.8, seed=m)
            v = gain * rnd.uniform(0.75, 1.0) * (1.0 if st % 4 == 0 else 0.8)
            p = at(b, st) + hum(st)
            pan = 0.75 if st % 2 else 1.25
            add(mL, arp_cache[m], p, 0.16 * v * (2.0 - pan)); add(mR, arp_cache[m], p, 0.16 * v * pan)
            add(dly, arp_cache[m], p, 0.12 * v); add(rev, arp_cache[m], p, 0.03 * v)

    for b in range(BARS):
        s = sec(b)
        ch = PROG[b]
        root = CH[ch][0]
        nroot = CH[PROG[(b + 1) % BARS]][0]
        odd = b % 2 == 1
        # ---- drums
        if b in (0, 4, 12, 16, 24, 28):
            crash(b)
        if s == 'I' and b < 2:
            kpat = [0, 4, 8, 12]
        elif s in ('I', 'A', 'B2', 'A2'):
            kpat = [0, 6, 8, 11] if odd and b not in (11, 19) else [0, 6, 8]
        elif s == 'B1':
            kpat = [0, 7, 10] if odd else [0, 10]
        elif s == 'D':
            kpat = [0, 4, 8, 12] if b == 23 else [0]
        elif s == 'U':
            kpat = [0, 4, 8, 12]
        else:
            kpat = [0]
        for st in kpat:
            k_(b, st)
        if s in ('A', 'B2', 'A2') or (s == 'I' and b >= 2):
            sn(b, 4); sn(b, 12)
            if not odd:
                sn(b, 7, 0.2, True)
            if s != 'I' and odd:
                sn(b, 15, 0.18, True)
        if s == 'I' and b == 3:
            for st, v in ((13, .45), (14, .6), (15, .8)):
                sn(b, st, v)
        if s == 'B1':
            sn(b, 8)
            sn(b, 14, 0.2, True)
        if b == 23:
            for st in range(0, 8, 2):
                sn(b, st, 0.3 + 0.03 * st)
            for st in range(8, 16):
                sn(b, st, 0.5 + 0.05 * (st - 8))
        if s == 'U':
            if b == 28:
                for st in range(0, 16, 2):
                    sn(b, st, 0.45 + 0.015 * st)
            elif b == 29:
                for st in range(0, 8, 2):
                    sn(b, st, 0.6)
                for st in range(8, 16):
                    sn(b, st, 0.62 + 0.02 * (st - 8))
            else:
                for st in range(16):
                    sn(b, st, 0.7 + 0.02 * st)
        if s == 'F':
            sn(b, 4)
            for st, ti in ((8, 0), (9, 0), (10, 1), (11, 1), (12, 2), (13, 2), (14, 3), (15, 3)):
                tom(b, st, ti, 0.8 + 0.03 * (st - 8))
        if b in (11, 19):
            fill = [(12, 0), (13, 1), (14, 2), (15, 3)] if b == 11 else \
                   [(8, 0), (10, 0), (11, 1), (12, 1), (13, 2), (14, 3), (15, 3)]
            for st, ti in fill:
                tom(b, st, ti)
        # hats / ride
        if s == 'I' and b < 2 or (s == 'D' and b < 23):
            for st in (2, 6, 10, 14):
                hat(b, st, 0.75 if s == 'D' else 0.85)
        elif s == 'B1':
            for st in range(0, 16, 2):
                rd(b, st, 1.0 if st % 4 == 0 else 0.7)
            for st in (2, 6, 10, 14):
                hat(b, st, 0.45)
        else:
            last = 8 if s == 'F' else 16
            for st in range(last):
                if b in (11, 19) and st >= 12 - (4 if b == 19 else 0):
                    break
                open_ = (st == 14 and (odd or s == 'A2')) or (st == 6 and s == 'A2' and odd)
                if st == 15 and (odd or s == 'A2'):
                    continue
                v = 0.95 if st % 4 == 2 else (0.72 if st % 2 == 0 else 0.45)
                if s == 'B2':
                    v *= 0.6
                if s == 'U':
                    v *= 0.7 + 0.1 * (b - 28) + 0.01 * st
                if b == 23:
                    v *= 0.4 + 0.035 * st
                hat(b, st, v, open_)
            if s == 'B2':
                for st in range(0, 16, 4):
                    rd(b, st, 0.8)
        # ---- bass
        if s in ('I', 'A', 'A2'):
            if CH[ch][3]:
                pat = BASS_MAJ
            else:
                pat = BASS_A2 if PROG[b - 1] == ch and b % 2 == 1 else BASS_A1
        elif s in ('B1', 'B2'):
            pat = BASS_B
        elif s == 'D':
            pat = BASS_D
        elif s == 'U':
            pat = BASS_U
        else:
            pat = BASS_F
        bright = {'I': 0.35 + 0.15 * b, 'A': 0.8, 'B1': 0.65, 'B2': 0.7, 'D': 0.25, 'A2': 0.95,
                  'U': 0.55 + 0.2 * (b - 28), 'F': 1.0}[s]
        for st, ln, iv, vel in pat:
            if iv == 'A':
                iv = (nroot - 1 - root) if nroot != root else -2
            bass_note(b, st, ln, root + iv, vel, bright)
        # ---- stabs / pads / arp
        sb = {'I': 0.6, 'A': 0.8, 'B2': 0.7, 'A2': 1.0, 'U': 0.6 + 0.15 * (b - 28), 'F': 1.0}.get(s)
        if s in ('A', 'A2') or (s == 'I' and b >= 2):
            for st, ln, v in STAB_A:
                stab(b, st, ln, ch, v, sb)
        elif s == 'B2':
            for st, ln, v in STAB_B2:
                stab(b, st, ln, ch, v, sb, 0.8)
        elif s == 'U':
            for st, ln, v in STAB_U:
                stab(b, st, ln, ch, v, sb)
        elif s == 'F':
            stab(b, 0, 2, ch, 1.0, sb)
        if s in ('B1', 'B2'):
            pad(b, ch, 1.0)
        elif s == 'D':
            pad(b, ch, 1.3)
        elif s == 'A2':
            pad(b, ch, 0.5)
        elif s == 'I' and b < 2:
            pad(b, ch, 0.6)
        if s == 'D':
            arp(b, ch, 1.0)
        elif s == 'A2':
            arp(b, ch, 0.55)
        elif s == 'U':
            arp(b, ch, 0.6 + 0.1 * (b - 28))
    print("parts placed (bass notes %d, stabs %d)" % (len(bass_cache), len(stab_cache)), flush=True)

    # riser over the build (bars 29-31): stereo noise through a rising band-pass
    T = 3 * BAR
    for side, sd in ((dL, 60), (dR, 61)):
        nz = noise(random.Random(sd), T)
        ic1 = ic2 = 0.0
        out = zeros(T)
        a1 = a2 = a3 = 0.0
        for i in range(T):
            x = i / T
            if (i & 31) == 0:
                g = math.tan(math.pi * (300.0 * (30.0 ** x)) / SR)
                kq = 0.7
                a1 = 1.0 / (1.0 + g * (g + kq)); a2 = g * a1; a3 = g * a2
            v3 = nz[i] - ic2
            v1 = a1 * ic1 + a2 * v3
            v2 = ic2 + a2 * ic1 + a3 * v3
            ic1 = v1 + v1 - ic1; ic2 = v2 + v2 - ic2
            out[i] = v1 * x * x
        add(side, out, 28 * BAR, 0.16)
        add(rev, out, 28 * BAR, 0.04)

    # ---- lead
    def notes_for(bars, transform=None):
        out = []
        for b in bars:
            for st, ln, m, v in LEAD[b]:
                if transform:
                    m = transform(m)
                n_on = int(ln * S16) if ln <= 0.5 else int(ln * S16) - int(0.07 * S16)
                out.append((at(b, st), n_on, m, v))
        return out

    leadL, leadR = zeros(N), zeros(N)
    for bars, br, sd, vr, vd, g in ((range(4, 12), 1.0, 2, 5.5, 0.010, 1.0),
                                     (range(12, 20), 0.72, 3, 5.0, 0.013, 1.0),
                                     (range(24, 31), 1.08, 4, 5.5, 0.010, 1.0)):
        lL, lR = lead_line(notes_for(bars), N + SR, br, sd, vr, vd)
        add(leadL, lL, 0, 0.3 * g); add(leadR, lR, 0, 0.3 * g)
        add(rev, lL, 0, 0.09); add(rev, lR, 0, 0.09)
        add(dly, lL, 0, 0.07); add(dly, lR, 0, 0.07)
    hL, hR = lead_line(notes_for(range(24, 28), third_below), N + SR, 0.9, 5, 5.2, 0.008,
                       det=(-15.0, 3.0, -3.0, 15.0))
    add(leadL, hL, 0, 0.19); add(leadR, hR, 0, 0.12)
    add(rev, hL, 0, 0.04)
    print("lead rendered", flush=True)

    # ---- sidechain-style ducking keyed from the kick
    duck = zeros(N)
    D = int(0.25 * SR)
    att = int(0.004 * SR)
    shape = [j / att if j < att else math.exp(-(j - att) / (0.09 * SR)) for j in range(D)]
    for p in kicks:
        for j in range(D):
            q = (p + j) % N
            if shape[j] > duck[q]:
                duck[q] = shape[j]
    rL, rR = reverb(rev, 1.25)
    eL, eR = pingpong(dly, 1.1)
    print("fx rendered", flush=True)

    L = array('d', [c + l + bs * (1.0 - 0.5 * dk) + (ml + rl) * (1.0 - 0.3 * dk) + ll + el
                    for c, l, bs, ml, rl, ll, el, dk in zip(dC, dL, bass, mL, rL, leadL, eL, duck)])
    R = array('d', [c + r + bs * (1.0 - 0.5 * dk) + (mr + rr) * (1.0 - 0.3 * dk) + lr + er
                    for c, r, bs, mr, rr, lr, er, dk in zip(dC, dR, bass, mR, rR, leadR, eR, duck)])
    return master(L, R)


def master(L, R, target_rms_db=-17.0, ceil_db=-1.5):
    L, R = dc_block(L), dc_block(R)
    lvl = math.sqrt((rms(L) ** 2 + rms(R) ** 2) / 2)
    g = 10 ** (-18.0 / 20.0) / lvl
    drv = 1.3
    L = array('d', [math.tanh(drv * g * v) / drv for v in L])   # gentle bus saturation
    R = array('d', [math.tanh(drv * g * v) / drv for v in R])
    ceil = 10 ** (ceil_db / 20.0)
    pre = 10 ** ((target_rms_db + 18.0) / 20.0)
    for _ in range(2):
        oL, oR = limiter(array('d', [v * pre for v in L]), array('d', [v * pre for v in R]), ceil)
        got = db(math.sqrt((rms(oL) ** 2 + rms(oR) ** 2) / 2))
        pre *= 10 ** ((target_rms_db - got) / 20.0)
    return oL, oR


# ------------------------------------------------------- encode / measure
def find_ffmpeg():
    for c in (os.environ.get("RUSTCOP_FFMPEG"), os.environ.get("FFMPEG"), shutil.which("ffmpeg")):
        if c and os.path.isfile(c):
            return c
    hits = sorted(glob.glob(FALLBACK_FFMPEG))
    if hits:
        return hits[-1]
    sys.exit("No ffmpeg with libvorbis found. Set RUSTCOP_FFMPEG=<path to ffmpeg.exe>.")


def encode(ff, L, R, path):
    inter = [0.0] * (2 * len(L))
    inter[0::2] = L
    inter[1::2] = R
    cmd = [ff, "-y", "-v", "error", "-f", "f32le", "-ar", str(SR), "-ac", "2", "-i", "-",
           "-c:a", "libvorbis", "-q:a", "6", "-map_metadata", "-1",
           "-fflags", "+bitexact", "-flags:a", "+bitexact", path]
    r = subprocess.run(cmd, input=array('f', inter).tobytes(), capture_output=True)
    if r.returncode:
        sys.exit(r.stderr.decode(errors="replace"))


def decode(ff, path):
    r = subprocess.run([ff, "-v", "error", "-i", path, "-f", "f32le", "-ac", "2", "-ar", str(SR), "-"],
                       capture_output=True)
    if r.returncode:
        raise RuntimeError(r.stderr.decode(errors="replace"))
    x = array('f')
    x.frombytes(r.stdout)
    return x[0::2], x[1::2]


def report(ff, src=None):
    L, R = decode(ff, OUT)
    n = len(L)
    pk = max(max(map(abs, L)), max(map(abs, R)))
    lv = math.sqrt((rms(L) ** 2 + rms(R) ** 2) / 2)
    corr = sum(a * b for a, b in zip(L, R)) / (rms(L) * rms(R) * n)
    print("decoded %d samples (expected %d, %s)  %.3f s  peak %.2f dBFS  rms %.2f dBFS  crest %.1f dB  corr %.3f"
          % (n, N, "exact" if n == N else "MISMATCH", n / SR, db(pk), db(lv), db(pk) - db(lv), corr))
    for name, ch in (("L", L), ("R", R)):
        diffs = sorted(abs(ch[i + 1] - ch[i]) for i in range(0, n - 1, 7))
        print("seam %s: |last-first| %.5f  step p50 %.5f p99 %.5f" %
              (name, abs(ch[0] - ch[-1]), diffs[len(diffs) // 2], diffs[int(len(diffs) * 0.99)]))
    if src is not None:
        sL = src[0]
        seg = 8192
        lag = min(range(-256, 257), key=lambda lg: sum((L[4 * seg + i + lg] - sL[4 * seg + i]) ** 2
                                                       for i in range(0, seg, 8)))
        err = [L[i] - sL[i % N] for i in list(range(n - 441, n)) + list(range(441))]
        print("decode lag %d samples, seam error rms %.1f dBFS (+-10 ms around the loop point)" %
              (lag, db(rms(err))))
    with open(OUT, "rb") as fh:
        print("md5", hashlib.md5(fh.read()).hexdigest())


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--verify", action="store_true", help="measure only, do not regenerate")
    a = ap.parse_args()
    ff = find_ffmpeg()
    src = None
    if not a.verify:
        L, R = render()
        for _ in range(4):   # Vorbis can overshoot the PCM peak: re-encode until <= -1.2 dBFS
            encode(ff, L, R, OUT)
            dL, dR = decode(ff, OUT)
            pk = db(max(max(map(abs, dL)), max(map(abs, dR))))
            if pk <= -1.2:
                break
            g = 10 ** ((-1.2 - pk - 0.2) / 20.0)
            L = array('d', [v * g for v in L]); R = array('d', [v * g for v in R])
        src = (L, R)
        print("wrote", OUT)
    report(ff, src)


if __name__ == "__main__":
    main()
