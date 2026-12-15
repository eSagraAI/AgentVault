#!/usr/bin/env python3
"""Generate the original 40-second AgentVault launch soundtrack.

Everything is synthesized in code: no third-party samples, no royalties.
Tempo: 120 BPM (beat = 0.5 s, bar = 2 s). Timeline:
  0.0  hook / tense pulse
  4.0  problem montage
  9.0  vault reveal arpeggios
  16.0 approval build (snare roll + riser)
  20.0 DROP on Approve click (clean UI click layered on the drop)
  26.0  three proof hits at 26.0, 27.0, 28.0
  32.0 logo boom / anthem closing
  38.0 final resolved chord, tail to 40.0
"""
from __future__ import annotations

import math
import shutil
import subprocess
import sys
import wave
from pathlib import Path

import numpy as np

SR = 48000
DUR = 40.0
N = int(SR * DUR)
BPM = 120.0
BEAT = 60.0 / BPM
BAR = 4 * BEAT

ROOT = Path(__file__).resolve().parents[1]
OUT_DIR = ROOT / "out"
AUDIO_DIR = ROOT / "public" / "audio"
OUT_DIR.mkdir(parents=True, exist_ok=True)
AUDIO_DIR.mkdir(parents=True, exist_ok=True)

RNG = np.random.default_rng(20261215)

NOTE_BASE = {
    "C": 0,
    "C#": 1,
    "Db": 1,
    "D": 2,
    "D#": 3,
    "Eb": 3,
    "E": 4,
    "F": 5,
    "F#": 6,
    "Gb": 6,
    "G": 7,
    "G#": 8,
    "Ab": 8,
    "A": 9,
    "A#": 10,
    "Bb": 10,
    "B": 11,
}


def midi_name(name: str) -> int:
    if len(name) == 2:
        pitch, octave = name[0], name[1]
    else:
        pitch, octave = name[:2], name[2:]
    return 12 * (int(octave) + 1) + NOTE_BASE[pitch]


def hz(note: int | str) -> float:
    m = midi_name(note) if isinstance(note, str) else note
    return 440.0 * (2.0 ** ((m - 69) / 12.0))


def t_axis(duration: float) -> np.ndarray:
    return np.arange(int(round(duration * SR))) / SR


def smooth_attack_release(length: int, attack: float, release: float) -> np.ndarray:
    env = np.ones(length, dtype=np.float64)
    a = min(int(attack * SR), length)
    r = min(int(release * SR), length)
    if a > 0:
        env[:a] *= np.linspace(0.0, 1.0, a, endpoint=False) ** 1.5
    if r > 0:
        env[-r:] *= np.linspace(1.0, 0.0, r) ** 1.5
    return env


def add_stereo(buf: np.ndarray, start: float, sig: np.ndarray, gain: float = 1.0, pan: float = 0.0) -> None:
    """Add mono or stereo signal into stereo buffer at start seconds."""
    start_i = int(round(start * SR))
    if start_i >= N:
        return
    if start_i < 0:
        sig = sig[-start_i:]
        start_i = 0
    end_i = min(N, start_i + len(sig))
    if end_i <= start_i:
        return
    s = sig[: end_i - start_i]
    if s.ndim == 1:
        angle = (pan + 1.0) * math.pi / 4.0
        gl, gr = math.cos(angle), math.sin(angle)
        buf[start_i:end_i, 0] += s * gain * gl
        buf[start_i:end_i, 1] += s * gain * gr
    else:
        buf[start_i:end_i, 0] += s[:, 0] * gain
        buf[start_i:end_i, 1] += s[:, 1] * gain


def fft_filter(sig: np.ndarray, sr: int, low: float | None = None, high: float | None = None) -> np.ndarray:
    """Simple zero-phase FFT brick-ish filter with soft slopes."""
    n = len(sig)
    spec = np.fft.rfft(sig)
    freqs = np.fft.rfftfreq(n, 1.0 / sr)
    mask = np.ones_like(freqs)
    if low is not None:
        mask *= 1.0 / (1.0 + (low / np.maximum(freqs, 1e-6)) ** 4)
    if high is not None:
        mask *= 1.0 / (1.0 + (freqs / high) ** 4)
    return np.fft.irfft(spec * mask, n=n)


def make_kick(duration: float = 0.55, drive: float = 1.0) -> np.ndarray:
    t = t_axis(duration)
    freq = 46.0 + 135.0 * np.exp(-t * 30.0)
    phase = 2.0 * math.pi * np.cumsum(freq) / SR
    body = np.sin(phase) * np.exp(-t * 8.2)
    click = RNG.standard_normal(len(t)) * np.exp(-t * 220.0) * 0.12
    tail = np.sin(2.0 * math.pi * 43.0 * t) * np.exp(-t * 5.0) * 0.22
    sig = np.tanh((body + click + tail) * drive * 1.3)
    return sig * smooth_attack_release(len(t), 0.001, 0.04)


def make_clap(duration: float = 0.35) -> np.ndarray:
    t = t_axis(duration)
    n = len(t)
    noise = RNG.standard_normal(n)
    band = fft_filter(noise, SR, low=900.0, high=7000.0)
    env = np.zeros(n)
    for delay_ms, amp in [(0.0, 0.55), (9.0, 0.75), (19.0, 1.0)]:
        d = int(delay_ms / 1000.0 * SR)
        if d < n:
            env[d:] += amp * np.exp(-t[: n - d] * 85.0)
    body = np.sin(2.0 * math.pi * 185.0 * t) * np.exp(-t * 28.0) * 0.28
    return (band * env * 0.65 + body) * smooth_attack_release(n, 0.001, 0.03)


def make_snare_short(duration: float = 0.16, tone: float = 190.0) -> np.ndarray:
    t = t_axis(duration)
    noise = RNG.standard_normal(len(t))
    band = fft_filter(noise, SR, low=1200.0, high=8000.0)
    env = np.exp(-t * 38.0)
    body = np.sin(2.0 * math.pi * tone * t) * np.exp(-t * 26.0) * 0.35
    return (band * env * 0.55 + body) * smooth_attack_release(len(t), 0.0005, 0.02)


def make_hat(duration: float = 0.09, open_hat: bool = False) -> np.ndarray:
    d = 0.32 if open_hat else duration
    t = t_axis(d)
    noise = RNG.standard_normal(len(t))
    high = fft_filter(noise, SR, low=6500.0)
    decay = 11.0 if open_hat else 58.0
    env = np.exp(-t * decay)
    metallic = np.sin(2.0 * math.pi * 8200.0 * t) * np.exp(-t * 60.0) * 0.08
    sig = high * env * 0.55 + metallic
    return sig * smooth_attack_release(len(t), 0.0005, 0.01)


def make_click(duration: float = 0.09) -> np.ndarray:
    """Clean UI approval click: crisp high transient + tiny wood tick."""
    t = t_axis(duration)
    n = len(t)
    noise = RNG.standard_normal(n)
    high = fft_filter(noise, SR, low=1800.0, high=11000.0)
    transient = high * np.exp(-t * 520.0) * 0.55
    ping = np.sin(2.0 * math.pi * 2380.0 * t) * np.exp(-t * 190.0) * 0.30
    low_tick = np.sin(2.0 * math.pi * 620.0 * t) * np.exp(-t * 220.0) * 0.18
    return (transient + ping + low_tick) * smooth_attack_release(n, 0.0002, 0.01)


def make_boom(duration: float = 2.0, start_freq: float = 72.0, end_freq: float = 30.0) -> np.ndarray:
    t = t_axis(duration)
    freq = end_freq + (start_freq - end_freq) * np.exp(-t * 6.5)
    phase = 2.0 * math.pi * np.cumsum(freq) / SR
    sub = np.sin(phase) * np.exp(-t * 2.6)
    rumble = fft_filter(RNG.standard_normal(len(t)), SR, low=30.0, high=220.0) * np.exp(-t * 8.0) * 0.35
    air = fft_filter(RNG.standard_normal(len(t)), SR, low=250.0, high=3200.0) * np.exp(-t * 14.0) * 0.12
    return (sub * 0.95 + rumble + air) * smooth_attack_release(len(t), 0.002, 0.08)


def make_crash(duration: float = 1.8) -> np.ndarray:
    t = t_axis(duration)
    noise = RNG.standard_normal(len(t))
    high = fft_filter(noise, SR, low=2800.0, high=13000.0)
    env = np.exp(-t * 2.9) * (1.0 - np.exp(-t * 55.0))
    return high * env * 0.5


def make_whoosh(duration: float, up: bool = True, gain: float = 1.0) -> np.ndarray:
    t = t_axis(duration)
    n = len(t)
    x = t / max(duration, 1e-4)
    noise = RNG.standard_normal(n)
    if up:
        env = x ** 2.4
        band = fft_filter(noise, SR, low=220.0, high=4200.0)
        sweep_f = 95.0 * (6.0 ** x)
    else:
        env = (1.0 - x) ** 2.0
        band = fft_filter(noise, SR, low=260.0, high=5200.0)
        sweep_f = 680.0 * (0.24 ** x)
    env *= np.minimum(1.0, (1.0 - x) * 18.0) if up else np.minimum(1.0, x * 14.0)
    sweep = np.sin(2.0 * math.pi * np.cumsum(sweep_f) / SR) * env * 0.10
    sig = band * env * 0.55 + sweep
    return sig * gain


def make_riser(duration: float) -> np.ndarray:
    t = t_axis(duration)
    n = len(t)
    x = t / duration
    noise = RNG.standard_normal(n)
    env = x ** 2.6
    band = fft_filter(noise, SR, low=320.0, high=9000.0)
    sweep_f = 160.0 * (10.0 ** x)
    sweep = np.sin(2.0 * math.pi * np.cumsum(sweep_f) / SR) * x ** 2.2 * 0.16
    return band * env * 0.55 + sweep


def pluck(freq: float, duration: float = 0.45, brightness: float = 1.0) -> np.ndarray:
    t = t_axis(duration)
    env = (1.0 - np.exp(-t * 240.0)) * np.exp(-t * 7.2)
    sig = (
        np.sin(2.0 * math.pi * freq * t)
        + 0.34 * brightness * np.sin(2.0 * math.pi * freq * 2.0 * t)
        + 0.16 * brightness * np.sin(2.0 * math.pi * freq * 3.0 * t)
        + 0.06 * brightness * np.sin(2.0 * math.pi * freq * 4.0 * t)
    )
    return sig * env * 0.55


def lead_note(freq: float, duration: float = 0.9) -> np.ndarray:
    t = t_axis(duration)
    vibrato = 1.0 + 0.0045 * np.sin(2.0 * math.pi * 5.2 * t)
    phase = 2.0 * math.pi * np.cumsum(freq * vibrato) / SR
    sig = (
        np.sin(phase)
        + 0.30 * np.sin(2.0 * phase)
        + 0.12 * np.sin(3.0 * phase)
        + 0.05 * np.sin(4.0 * phase)
    )
    env = smooth_attack_release(len(t), min(0.06, duration * 0.2), min(0.28, duration * 0.4))
    return sig * env * 0.42


def bass_note(freq: float, duration: float = 0.2, punch: float = 1.0) -> np.ndarray:
    t = t_axis(duration)
    env = (1.0 - np.exp(-t * 320.0)) * np.exp(-t * 9.0)
    sig = (
        np.sin(2.0 * math.pi * freq * t)
        + 0.34 * np.sin(2.0 * math.pi * freq * 2.0 * t)
        + 0.12 * np.sin(2.0 * math.pi * freq * 3.0 * t)
    )
    return np.tanh(sig * env * 1.2 * punch) * 0.55


# Chords: (start, end, root note for bass, triad/voicing notes, pad gain)
CHORDS = [
    (0.0, 4.0, "D2", ["D2", "A2", "D3", "F3", "A3"], 0.85),
    (4.0, 6.0, "Bb1", ["Bb2", "D3", "F3", "Bb3"], 0.88),
    (6.0, 8.0, "G1", ["G2", "Bb2", "D3", "G3"], 0.88),
    (8.0, 10.0, "A1", ["A2", "C#3", "E3", "A3"], 0.92),
    (10.0, 12.0, "D2", ["D2", "D3", "F3", "A3"], 0.82),
    (12.0, 14.0, "Bb1", ["Bb2", "D3", "F3", "Bb3"], 0.82),
    (14.0, 16.0, "C2", ["C3", "E3", "G3", "C4"], 0.86),
    (16.0, 18.0, "D2", ["D2", "D3", "F3", "A3", "D4"], 0.88),
    (18.0, 20.0, "A1", ["A2", "E3", "A3", "C#4"], 0.92),
    (20.0, 22.0, "D2", ["D2", "D3", "F3", "A3", "D4"], 1.12),
    (22.0, 24.0, "Bb1", ["Bb2", "D3", "F3", "Bb3", "D4"], 1.12),
    (24.0, 26.0, "F1", ["F2", "C3", "F3", "A3", "C4"], 1.12),
    (26.0, 28.0, "C2", ["C3", "E3", "G3", "C4", "E4"], 1.22),
    (28.0, 30.0, "Bb1", ["Bb2", "D3", "F3", "Bb3", "D4"], 1.20),
    (30.0, 32.0, "C2", ["C3", "E3", "G3", "C4", "E4"], 1.22),
    (32.0, 34.0, "D2", ["D2", "D3", "F3", "A3", "D4"], 1.15),
    (34.0, 36.0, "Bb1", ["Bb2", "D3", "F3", "Bb3", "D4"], 1.12),
    (36.0, 38.0, "F1", ["F2", "C3", "F3", "A3", "C4"], 1.10),
    (38.0, 40.0, "D2", ["D2", "A2", "D3", "F#3", "A3", "D4"], 1.05),
]


def chord_at(time: float):
    for c in CHORDS:
        if c[0] <= time < c[1]:
            return c
    return CHORDS[-1]


def build_pad_bus() -> np.ndarray:
    bus = np.zeros((N, 2), dtype=np.float64)
    breakpoints = [0.0, 4.0, 9.0, 16.0, 20.0, 26.0, 32.0, 38.0, 40.0]
    for idx, (start, end, _root, notes, gain) in enumerate(CHORDS):
        dur = end - start
        length = int(round(dur * SR))
        t = t_axis(dur)
        env = smooth_attack_release(length, 0.24 if start > 0 else 0.8, 0.42 if end < 40 else 0.8)
        chord_sig = np.zeros((length, 2), dtype=np.float64)
        for ni, note in enumerate(notes):
            f = hz(note)
            for voice, det in enumerate((-0.075, 0.0, 0.075)):
                ff = f * (2.0 ** (det / 12.0))
                phase = 2.0 * math.pi * ff * t + (idx * 0.31 + ni * 0.77 + voice * 0.5)
                wave_sig = (
                    np.sin(phase)
                    + 0.42 * np.sin(2.0 * phase + 0.4)
                    + 0.22 * np.sin(3.0 * phase + 0.9)
                    + 0.12 * np.sin(4.0 * phase + 1.3)
                    + 0.065 * np.sin(5.0 * phase + 0.2)
                    + 0.035 * np.sin(6.0 * phase + 0.7)
                )
                amp = 0.16 / (1.0 + ni * 0.15) * (1.0 if voice != 1 else 0.7)
                pan = -0.65 if voice == 0 else (0.65 if voice == 2 else 0.0)
                angle = (pan + 1.0) * math.pi / 4.0
                chord_sig[:, 0] += wave_sig * amp * math.cos(angle)
                chord_sig[:, 1] += wave_sig * amp * math.sin(angle)
        # soft saturate and scale
        chord_sig = np.tanh(chord_sig * 0.9) / 0.9 * gain * 0.042
        chord_sig *= env[:, None]
        add_stereo(bus, start, chord_sig)

    # warm sub drone through the tension first half
    t = t_axis(20.0)
    drone_env = smooth_attack_release(len(t), 1.2, 1.2)
    drone = (
        np.sin(2.0 * math.pi * hz("D2") * t)
        + 0.35 * np.sin(2.0 * math.pi * hz("A1") * t + 0.8)
    ) * (0.085 * (0.72 + 0.28 * np.sin(2.0 * math.pi * 0.125 * t))) * drone_env
    add_stereo(bus, 0.0, drone, pan=0.0)
    return bus


def build_bass_bus() -> np.ndarray:
    bus = np.zeros((N, 2), dtype=np.float64)
    # 4-9: dark pulsing eighth-note bass
    t_cur = 4.0
    while t_cur < 8.75:
        _s, _e, root, _notes, _g = chord_at(t_cur)
        f = hz(root if midi_name(root) >= 31 else midi_name(root) + 12)
        gain = 0.52
        add_stereo(bus, t_cur, bass_note(f, 0.19, 0.7), gain=gain, pan=0.0)
        t_cur += 0.25
    # 9-19.5: driving eighth/16th pulse
    t_cur = 9.0
    steps = [1.0, 0.0, 0.72, 0.55, 1.0, 0.0, 0.8, 0.62]
    i = 0
    while t_cur < 19.5 - 1e-6:
        _s, _e, root, _notes, _g = chord_at(t_cur)
        f = hz(root)
        if f < 42.0:
            f *= 2.0
        g = 0.52 if t_cur < 16.0 else 0.64
        if steps[i % len(steps)] > 0:
            add_stereo(bus, t_cur, bass_note(f, 0.18, 1.0), gain=g * steps[i % len(steps)], pan=0.0)
        t_cur += 0.125
        i += 1
    # 20-38: drop and proof groove, driving pattern
    pattern = [1.0, 0.0, 0.78, 0.62, 1.0, 0.0, 0.7, 0.55]
    t_cur = 20.0
    i = 0
    while t_cur < 38.0 - 1e-6:
        _s, _e, root, _notes, _g = chord_at(t_cur)
        f = hz(root)
        if f < 42.0:
            f *= 2.0
        if pattern[i % len(pattern)] > 0:
            proof_boost = 0.62 if t_cur < 26.0 else 0.84
            add_stereo(bus, t_cur, bass_note(f, 0.17, 1.15), gain=proof_boost * pattern[i % len(pattern)], pan=0.0)
        t_cur += 0.125
        i += 1
    # final root bloom under the clean tail
    f = hz("D2")
    add_stereo(bus, 38.0, bass_note(f, 1.8, 0.8), gain=0.52, pan=0.0)
    return bus


def build_arp_bus() -> np.ndarray:
    bus = np.zeros((N, 2), dtype=np.float64)
    # sparse high ticks 0.5-8
    t_cur = 0.5
    i = 0
    while t_cur < 8.0 - 1e-6:
        if i % 2 == 1:
            _s, _e, _root, notes, _g = chord_at(t_cur)
            f = hz(notes[-1]) * 2.0
            add_stereo(bus, t_cur, pluck(f, 0.32, 0.5), gain=0.15, pan=(-0.25 if i % 4 == 1 else 0.25))
        t_cur += 0.25
        i += 1
    # 8-16 eighth-note arp growing
    seq = [0, 2, 1, 3, 2, 1, 3, 2]
    t_cur = 8.0
    i = 0
    while t_cur < 16.0 - 1e-6:
        _s, _e, _root, notes, _g = chord_at(t_cur)
        idx = seq[i % len(seq)] % len(notes)
        f = hz(notes[idx]) * 2.0
        if f < 500:
            f *= 2.0
        gain = 0.13 + 0.10 * max(0.0, (t_cur - 9.0) / 7.0)
        add_stereo(bus, t_cur, pluck(f, 0.34, 0.9), gain=gain, pan=(-0.4 if i % 2 == 0 else 0.4))
        t_cur += 0.125 if t_cur >= 12.0 else 0.25
        i += 1
    # 16-20 intensifying 16ths
    seq = [0, 2, 1, 3, 2, 4, 3, 2, 1, 3, 2, 4, 3, 2, 1, 2]
    t_cur = 16.0
    i = 0
    while t_cur < 20.0 - 1e-6:
        _s, _e, _root, notes, _g = chord_at(t_cur)
        idx = seq[i % len(seq)] % len(notes)
        f = hz(notes[idx]) * 2.0
        if f < 430:
            f *= 2.0
        gain = 0.12 + 0.12 * ((t_cur - 16.0) / 4.0)
        add_stereo(bus, t_cur, pluck(f, 0.22, 1.2), gain=gain, pan=(-0.5 if i % 2 == 0 else 0.5))
        t_cur += 0.125
        i += 1
    # 20-32 drop / proof 16th arp
    seq = [0, 2, 1, 3, 2, 4, 3, 2, 1, 3, 2, 4, 3, 2, 4, 2]
    t_cur = 20.0
    i = 0
    while t_cur < 32.0 - 1e-6:
        _s, _e, _root, notes, _g = chord_at(t_cur)
        idx = seq[i % len(seq)] % len(notes)
        f = hz(notes[idx]) * 2.0
        if f < 430:
            f *= 2.0
        gain = 0.20 if t_cur < 26.0 else 0.27
        if 26.0 <= t_cur < 28.0 and abs(t_cur - round(t_cur)) < 0.01:
            gain *= 1.25
        add_stereo(bus, t_cur, pluck(f, 0.26, 1.25), gain=gain, pan=(-0.55 if i % 2 == 0 else 0.55))
        t_cur += 0.125
        i += 1
    # 32-38 shimmering wide arp
    seq = [0, 1, 2, 3, 2, 1, 2, 4, 3, 2, 1, 2, 3, 4, 3, 2]
    t_cur = 32.0
    i = 0
    while t_cur < 38.0 - 1e-6:
        _s, _e, _root, notes, _g = chord_at(t_cur)
        idx = seq[i % len(seq)] % len(notes)
        f = hz(notes[idx]) * 2.0
        if f < 520:
            f *= 2.0
        add_stereo(bus, t_cur, pluck(f, 0.3, 1.1), gain=0.18, pan=(-0.6 if i % 2 == 0 else 0.6))
        t_cur += 0.125
        i += 1
    return bus


def build_lead_bus() -> np.ndarray:
    bus = np.zeros((N, 2), dtype=np.float64)
    # Memorable D-minor motif for the release (20-26) and the closing (32-38).
    drop_notes = [
        (20.0, "D5", 0.72), (20.5, "F5", 0.48), (21.0, "A5", 0.92), (21.5, "G5", 0.45),
        (22.0, "F5", 0.68), (22.5, "D5", 0.45), (23.0, "C5", 0.68), (23.5, "D5", 0.45),
        (24.0, "A4", 0.68), (24.5, "C5", 0.45), (25.0, "F5", 0.92), (25.5, "E5", 0.42),
    ]
    close_notes = [
        (32.0, "D5", 0.9), (32.5, "F5", 0.45), (33.0, "A5", 0.9), (33.5, "G5", 0.45),
        (34.0, "F5", 0.9), (34.5, "D5", 0.45), (35.0, "Eb5", 0.42), (35.5, "D5", 0.42),
        (36.0, "A4", 0.9), (36.5, "C5", 0.45), (37.0, "F5", 0.85), (37.5, "E5", 0.45),
    ]
    proof_notes = [
        (26.0, "C5", 0.85), (26.5, "E5", 0.42), (27.0, "G5", 0.82), (27.5, "E5", 0.42),
        (28.0, "F5", 0.88), (28.5, "D5", 0.42), (29.0, "Bb4", 0.82), (29.5, "D5", 0.42),
        (30.0, "C5", 0.85), (30.5, "E5", 0.42), (31.0, "G5", 0.82), (31.5, "C6", 0.46),
    ]
    for start, note, dur in drop_notes + proof_notes + close_notes:
        add_stereo(bus, start, lead_note(hz(note), dur), gain=0.42, pan=0.0)
    return bus


def build_drums_and_hits():
    kick_bus = np.zeros((N, 2), dtype=np.float64)
    clap_bus = np.zeros((N, 2), dtype=np.float64)
    hat_bus = np.zeros((N, 2), dtype=np.float64)
    fx_bus = np.zeros((N, 2), dtype=np.float64)
    empty_bus = np.zeros((N, 2), dtype=np.float64)
    kick_times: list[float] = []

    kick = make_kick()
    kick_big = make_kick(0.7, 1.3)
    clap = make_clap()
    snare = make_snare_short()
    hat = make_hat()
    open_hat = make_hat(open_hat=True)
    click = make_click()

    def kick_at(t: float, gain: float = 0.75, big: bool = False):
        add_stereo(kick_bus, t, kick_big if big else kick, gain=gain)
        kick_times.append(t)

    # 0-4: faint pulse and sub heartbeats under the hook
    for t in [0.5, 1.5, 2.5, 3.5]:
        add_stereo(kick_bus, t, kick, gain=0.25 if t != 2.5 else 0.42)
        kick_times.append(t)
    add_stereo(fx_bus, 2.5, make_boom(1.5, 68.0, 32.0), gain=0.50)

    # 4-9 problem: muted quarter kick, backbeat clap, ticking hats
    for i in range(10):
        t = 4.0 + i * 0.5
        kick_at(t, gain=0.52)
    for t in [4.5, 5.5, 6.5, 7.5, 8.5]:
        add_stereo(clap_bus, t, clap, gain=0.24)
    for i in range(20):
        t = 4.0 + i * 0.25
        add_stereo(hat_bus, t, hat, gain=0.07 if i % 2 else 0.048, pan=(-0.25 if i % 2 else 0.25))
    # 6.0 slam accent for the big problem line
    add_stereo(fx_bus, 6.0, make_boom(1.2, 65.0, 33.0), gain=0.56)
    kick_at(6.0, gain=0.64, big=True)

    # 9-19.5 vault/build: four-on-floor kick, claps, hats
    for i in range(21):
        t = 9.0 + i * 0.5
        if t >= 19.5 - 1e-6:
            break
        kick_at(t, gain=0.58 if t < 16.0 else 0.64)
    for t in [9.5 + i for i in range(10)]:
        if t < 19.5:
            add_stereo(clap_bus, t, clap, gain=0.28 if t < 16.0 else 0.34)
    for i in range(int((19.5 - 9.0) / 0.125)):
        t = 9.0 + i * 0.125
        if abs((t * 2.0) % 1.0) < 1e-6 and i % 4 == 2:
            continue  # leave room for offbeat open hats
        add_stereo(hat_bus, t, hat, gain=0.048 if t < 16 else 0.06, pan=(-0.3 if i % 2 else 0.3))
    for t in [9.25 + i * 0.5 for i in range(20)]:
        if t < 19.5:
            add_stereo(hat_bus, t, open_hat, gain=0.11 if t < 16 else 0.14)

    # Build 16-20: snare roll accelerating, risers
    roll_start = 18.0
    steps = []
    t = roll_start
    while t < 20.0 - 1e-6:
        x = (t - roll_start) / 2.0
        if t < 19.5:
            steps.append((t, 0.08 + 0.22 * x ** 1.5))
            t += 0.125
        else:
            steps.append((t, 0.20 + 0.26 * ((t - 19.5) / 0.5)))
            t += 0.0625
    for t, g in steps:
        add_stereo(clap_bus, t, snare, gain=g, pan=(-0.15 if int(t * 8) % 2 else 0.15))
    add_stereo(fx_bus, 16.0, make_riser(4.0), gain=0.44)
    add_stereo(fx_bus, 19.2, make_whoosh(0.8, up=True), gain=0.6)

    # DROP at exactly 20.0
    add_stereo(fx_bus, 20.0, make_boom(2.2, 82.0, 31.0), gain=0.62)
    add_stereo(fx_bus, 20.0, make_crash(2.2), gain=0.32)
    add_stereo(fx_bus, 20.0, click, gain=1.25, pan=0.05)
    kick_at(20.0, gain=0.94, big=True)
    # 20-26 full groove
    for i in range(1, 12):
        t = 20.0 + i * 0.5
        kick_at(t, gain=0.80)
    for t in [20.5 + i for i in range(6)]:
        add_stereo(clap_bus, t, clap, gain=0.46)
    for t in [20.25 + i * 0.5 for i in range(12)]:
        add_stereo(hat_bus, t, open_hat, gain=0.16, pan=0.1)
    for i in range(int((26.0 - 20.0) / 0.125)):
        t = 20.0 + i * 0.125
        add_stereo(hat_bus, t, hat, gain=0.06 if i % 2 else 0.045, pan=(-0.35 if i % 2 else 0.35))

    # 26, 27, 28: three explicit hits on the proof statements
    for t in (26.0, 27.0, 28.0):
        add_stereo(fx_bus, t, make_boom(1.3, 72.0, 33.0), gain=0.50)
        add_stereo(fx_bus, t, make_crash(1.1), gain=0.24)
        add_stereo(clap_bus, t, clap, gain=0.46)
        kick_at(t, gain=0.88, big=True)
    # groove 26-38
    for i in range(int((38.0 - 26.0) / 0.5)):
        t = 26.0 + i * 0.5
        if abs(t - round(t)) < 1e-6 and t in (26.0, 27.0, 28.0):
            continue
        kick_at(t, gain=0.81 if t < 32.0 else 0.74)
    for i in range(12):
        t = 26.5 + i
        if t < 38.0:
            add_stereo(clap_bus, t, clap, gain=0.50 if t < 32.0 else 0.40)
    for i in range(int((38.0 - 26.0) / 0.125)):
        t = 26.0 + i * 0.125
        add_stereo(hat_bus, t, hat, gain=0.055 if i % 2 else 0.04, pan=(-0.3 if i % 2 else 0.3))
    for t in [26.25 + i * 0.5 for i in range(24)]:
        if t < 38.0:
            add_stereo(hat_bus, t, open_hat, gain=0.13 if t < 32 else 0.11)

    # build 30-32 into logo
    add_stereo(fx_bus, 30.0, make_riser(2.0), gain=0.42)
    for t in np.arange(30.5, 32.0 - 1e-6, 0.0625):
        x = (t - 30.5) / 1.5
        add_stereo(clap_bus, t, snare, gain=0.14 + 0.34 * x ** 1.4)
    add_stereo(fx_bus, 31.3, make_whoosh(0.7, up=True), gain=0.58)

    # logo boom at 32.0
    add_stereo(fx_bus, 32.0, make_boom(2.4, 90.0, 29.0), gain=0.78)
    add_stereo(fx_bus, 32.0, make_crash(2.6), gain=0.42)
    kick_at(32.0, gain=0.96, big=True)

    # final resolved hit at 38.0 and clean tail
    add_stereo(fx_bus, 38.0, make_boom(2.2, 75.0, 30.0), gain=0.66)
    add_stereo(fx_bus, 38.0, make_crash(2.0), gain=0.28)
    kick_at(38.0, gain=0.86, big=True)

    # Transition whooshes at hard cuts
    for cut, length, gain in [
        (4.0, 0.65, 0.36),
        (9.0, 0.70, 0.38),
        (16.0, 0.65, 0.34),
        (26.0, 0.55, 0.30),
        (32.0, 0.80, 0.40),
    ]:
        add_stereo(fx_bus, cut - length, make_whoosh(length, up=True), gain=gain, pan=-0.2)
    add_stereo(fx_bus, 9.0, make_boom(1.2, 66.0, 34.0), gain=0.36)
    add_stereo(fx_bus, 16.0, make_boom(1.0, 64.0, 35.0), gain=0.28)

    # Extra subtle accent for "Meet AgentVault." and tagline entries (spring text)
    add_stereo(fx_bus, 10.75, make_boom(0.8, 90.0, 48.0), gain=0.20)
    add_stereo(fx_bus, 22.0, make_boom(0.8, 86.0, 44.0), gain=0.22)

    return kick_bus, clap_bus, hat_bus, fx_bus, empty_bus, kick_times, click


def apply_sidechain(bus: np.ndarray, kick_times: list[float], depth: float = 0.52, decay: float = 11.0) -> np.ndarray:
    env = np.ones(N, dtype=np.float64)
    for kt in kick_times:
        start = int(round(kt * SR))
        if start >= N:
            continue
        dur = min(int(0.48 * SR), N - start)
        tt = np.arange(dur) / SR
        dip = 1.0 - depth * np.exp(-tt * decay)
        env[start:start + dur] = np.minimum(env[start:start + dur], dip)
    return bus * env[:, None]


def add_delay(bus: np.ndarray, delay_s: float, feedback: float = 0.22, iterations: int = 3) -> np.ndarray:
    out = bus.copy()
    d = int(round(delay_s * SR))
    shift = bus.copy()
    for i in range(iterations):
        shifted = np.zeros_like(shift)
        if d < N:
            shifted[d:] = shift[: N - d]
        if i % 2 == 0:
            shifted = shifted[:, ::-1]  # ping-pong
        out += shifted * (feedback ** (i + 1)) * 1.7
        shift = shifted
    return out


def make_reverb_ir(seconds: float = 2.2) -> np.ndarray:
    n = int(seconds * SR)
    t = np.arange(n) / SR
    ir = np.zeros((n, 2), dtype=np.float64)
    for ch in range(2):
        noise = RNG.standard_normal(n)
        noise = fft_filter(noise, SR, low=180.0, high=7200.0)
        env = np.exp(-t * 2.6) * (1.0 - np.exp(-t * 35.0))
        ir[:, ch] = noise * env
    ir /= np.max(np.abs(ir)) + 1e-9
    return ir


def fft_convolve_stereo(signal: np.ndarray, ir: np.ndarray) -> np.ndarray:
    n = len(signal)
    m = len(ir)
    size = 1
    while size < n + m - 1:
        size <<= 1
    out = np.zeros((n, 2), dtype=np.float64)
    for ch in range(2):
        a = np.fft.rfft(signal[:, ch], size)
        b = np.fft.rfft(ir[:, ch], size)
        conv = np.fft.irfft(a * b, n=size)[:n]
        out[:, ch] = conv
    return out


def main() -> int:
    print("Synthesizing pads, bass, arps, lead...")
    pad = build_pad_bus()
    bass = build_bass_bus()
    arp = add_delay(build_arp_bus(), 0.375, 0.24, 3)
    lead = add_delay(build_lead_bus(), 0.5, 0.20, 2)

    print("Synthesizing drums, hits and whooshes...")
    kick, clap, hat, fx, empty, kick_times, click = build_drums_and_hits()

    sc = [t for t in kick_times if 9.0 <= t < 38.0]
    pad_sc = apply_sidechain(pad, sc, depth=0.46)
    bass_sc = apply_sidechain(bass, sc, depth=0.58)
    arp_sc = apply_sidechain(arp, sc, depth=0.34)
    lead_sc = apply_sidechain(lead, sc, depth=0.30)

    print("Applying reverb...")
    wet_send = pad_sc * 0.72 + arp_sc * 0.78 + lead_sc * 0.95
    reverb = fft_convolve_stereo(wet_send, make_reverb_ir(2.3)) * 0.22

    mix = (
        kick * 0.95
        + clap * 0.90
        + hat * 0.86
        + fx * 0.92
        + pad_sc
        + bass_sc
        + arp_sc
        + lead_sc
        + reverb
    )
    # remove DC
    mix -= np.mean(mix, axis=0, keepdims=True)
    # gentle master glue + soft clip
    peak_pre = float(np.max(np.abs(mix)))
    mix = mix / (peak_pre + 1e-9) * 1.25
    mix = np.tanh(mix * 1.15) / 1.15
    # clean edges
    fade_in = int(0.04 * SR)
    mix[:fade_in] *= np.linspace(0.0, 1.0, fade_in)[:, None]
    fade_out_start = int(39.35 * SR)
    mix[fade_out_start:] *= np.linspace(1.0, 0.0, N - fade_out_start)[:, None] ** 1.4
    peak = float(np.max(np.abs(mix)))
    mix = mix / (peak + 1e-9) * 0.90
    # 16-bit stereo WAV
    wav_path = OUT_DIR / "soundtrack.wav"
    pcm = np.clip(mix * 32767.0, -32768, 32767).astype("<i2")
    with wave.open(str(wav_path), "wb") as wf:
        wf.setnchannels(2)
        wf.setsampwidth(2)
        wf.setframerate(SR)
        wf.writeframes(pcm.tobytes())
    print(f"Wrote {wav_path} ({wav_path.stat().st_size / 1e6:.2f} MB)")

    # encode MP3 for Remotion using local ffmpeg-static
    ffmpeg = ROOT / "node_modules" / "ffmpeg-static" / ("ffmpeg.exe" if sys.platform.startswith("win") else "ffmpeg")
    if not ffmpeg.exists():
        found = shutil.which("ffmpeg")
        if found:
            ffmpeg = Path(found)
    if ffmpeg.exists():
        mp3_path = AUDIO_DIR / "soundtrack.mp3"
        subprocess.run(
            [
                str(ffmpeg), "-y", "-hide_banner", "-loglevel", "error",
                "-i", str(wav_path),
                "-codec:a", "libmp3lame", "-b:a", "256k",
                "-metadata", "title=AgentVault Launch Film (Original Soundtrack)",
                "-metadata", "artist=AgentVault",
                str(mp3_path),
            ],
            check=True,
        )
        print(f"Encoded {mp3_path} ({mp3_path.stat().st_size / 1e6:.2f} MB)")
    else:
        print("ffmpeg not found; keeping WAV only (Remotion can still use it)", file=sys.stderr)

    # loudness / structure sanity report
    mono = np.mean(mix, axis=1)
    print("\nRMS by 1s window (dBFS):")
    for sec in range(0, 40, 2):
        seg = mono[sec * SR:(sec + 2) * SR]
        rms = math.sqrt(float(np.mean(seg ** 2)) + 1e-12)
        print(f"  {sec:02d}-{sec + 2:02d}s: {20 * math.log10(rms):6.1f} dB")
    print(f"Peak sample: {np.max(np.abs(mix)):.3f}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
