#!/usr/bin/env python3
"""Analyze a reference WAV for note onsets and frequency estimates.

Usage: python3 tools/analyze_tune.py reference/title_tune.wav
"""
import math
import struct
import sys
import time
import wave


def read_samples(path):
    w = wave.open(path, 'r')
    nch = w.getnchannels()
    rate = w.getframerate()
    nframes = w.getnframes()
    sw = w.getsampwidth()
    raw = w.readframes(nframes)
    w.close()
    if sw == 2:
        samples = list(struct.unpack(f'<{nframes * nch}h', raw))
    elif sw == 1:
        samples = [b - 128 for b in raw]
    else:
        samples = list(struct.unpack(f'<{nframes * nch}i', raw))
    if nch > 1:
        samples = samples[::nch]
    return samples, rate


def energy_env(samples, rate, win_ms=20):
    win = int(rate * win_ms / 1000)
    env = []
    for i in range(0, len(samples) - win, win):
        chunk = samples[i:i + win]
        rms = math.sqrt(sum(s * s for s in chunk) / win)
        env.append(rms)
    return env, win


def detect_onsets(env, win_ms=20, thresh_ratio=0.10, min_gap_ms=50):
    max_e = max(env) if env else 1
    noise = sorted(env)[:max(1, len(env) // 10)]
    noise_floor = sum(noise) / len(noise) if noise else 0
    thresh = max(max_e * thresh_ratio, noise_floor * 2)

    onsets = []
    active = False
    min_gap = max(1, int(min_gap_ms / win_ms))
    last_onset = -min_gap

    for i, e in enumerate(env):
        if not active and e > thresh:
            if i - last_onset >= min_gap:
                onsets.append(i)
                last_onset = i
                active = True
        elif active and e < thresh * 0.5:
            active = False

    return onsets, win_ms / 1000.0, max_e, noise_floor, thresh


def ac_freq(samples, start, end, rate, step=3):
    """Estimate frequency via autocorrelation (sampled for speed)."""
    n = min(end, len(samples)) - start
    if n < 64:
        return 0.0
    min_lag = max(2, int(rate / 2000))   # 2000 Hz max
    max_lag = min(n // 2, int(rate / 50))  # 50 Hz min

    best_lag = 0
    best_corr = -1.0
    for lag in range(min_lag, max_lag + 1, 2):
        corr = 0.0
        cnt = 0
        for j in range(start, end - lag, step):
            corr += samples[j] * samples[j + lag]
            cnt += 1
        if cnt > 0:
            corr /= cnt
        if corr > best_corr:
            best_corr = corr
            best_lag = lag

    if best_lag > 0 and best_corr > 0:
        return rate / best_lag
    return 0.0


def main():
    path = sys.argv[1] if len(sys.argv) > 1 else 'reference/title_tune.wav'
    print(f'Analyzing: {path}')
    samples, rate = read_samples(path)
    print(f'  {len(samples)} samples, {rate} Hz, {len(samples)/rate:.2f}s')

    env, win = energy_env(samples, rate)
    print(f'  energy envelope: {len(env)} windows of {win} samples ({win/rate*1000:.0f}ms)')

    onsets, win_s, max_e, noise_floor, thresh = detect_onsets(env)
    print(f'  max_energy={max_e:.0f}  noise_floor={noise_floor:.0f}  thresh={thresh:.0f}')
    print(f'  {len(onsets)} onsets detected')

    # Energy envelope summary (first 200 values at 20ms = 4s)
    print(f'\n  Energy envelope (first 4s, 20ms windows):')
    for i in range(0, min(200, len(env)), 5):
        bar = '#' * int(env[i] / max_e * 40) if max_e > 0 else ''
        print(f'    {i*0.02:5.2f}s  {env[i]:6.0f}  {bar}')

    if not onsets:
        print('  (no onsets found)')
        return

    # Print onsets with autocorrelation frequency
    t0 = time.time()
    print(f'\n  {"#":>4}  {"time":>7}  {"freq":>7}  {"dur":>6}  {"energy":>8}')
    print(f'  {"-"*4}  {"-"*7}  {"-"*7}  {"-"*6}  {"-"*8}')
    freqs = []
    for idx, onset in enumerate(onsets[:80]):
        t = onset * win_s
        s_start = onset * win
        s_end = min(s_start + win, len(samples))
        freq = ac_freq(samples, s_start, s_end, rate)
        energy = env[onset] if onset < len(env) else 0
        dur = (onsets[idx + 1] - onset) * win_s if idx + 1 < len(onsets) else 0
        if freq > 20:
            freqs.append(freq)
        print(f'  {idx:4d}  {t:7.3f}  {freq:7.1f}  {dur:6.3f}  {energy:8.0f}')

    elapsed = time.time() - t0
    print(f'\n  (autocorrelation took {elapsed:.1f}s)')

    if freqs:
        freqs.sort()
        print(f'\n  Frequency summary ({len(freqs)} segments):')
        print(f'    min={freqs[0]:.1f}  median={freqs[len(freqs)//2]:.1f}  max={freqs[-1]:.1f}')
        buckets = {}
        for f in freqs:
            b = int(f / 50) * 50
            buckets[b] = buckets.get(b, 0) + 1
        print('    Distribution (50 Hz buckets):')
        for b in sorted(buckets):
            print(f'      {b:4d}-{b+49:4d} Hz: {buckets[b]:3d}')


if __name__ == '__main__':
    main()