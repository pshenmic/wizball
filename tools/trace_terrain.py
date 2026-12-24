#!/usr/bin/env python3
"""Task 3: stitch the lv1_* frame captures into one terrain strip and
derive the collision heightmap.

Input:  reference/lv1_NNNNN.bmp  (384x272 BMPs, one per EVERY game frames,
        captured while the ball drifted right; the world scrolls 2 px/frame
        under a screen-centred ball) plus reference/lv1.json (game-frame
        stamps).
Output: assets/terrain_level1.png  (width_px x 200 stitched strip, 24-bit)
        src/levels/level1.rs       (HEIGHTMAP + LEVEL1 const)
        reference/terrain_report.md (seams, scores, spot checks)

Alignment: consecutive captures are cross-correlated over the terrain band
(vis y 60..165 — HUD above, cauldron row below), with the ball's screen
columns (x 135..185 at 320-wide, scaled to capture width) EXCLUDED from the
error sum: the ball paints the terrain it touches, contaminating luminance
correlation there (same masking rule as the fix2 drift measurement).
Shift search is 0..12 px (EVERY=4 frames x 2 px/frame + slack).

Heightmap: per strip column, the topmost non-background pixel inside the
terrain band. Background = the starfield black and the flat grey of empty
space; the terrain mass is the first run of grey rows. Columns where the
ball/cauldron ghosts corrupt the profile are smoothed (median filter) and
flagged in the report.
"""
import sys, os, json, math
sys.path.insert(0, 'tools')
import capture as c

REF = 'reference'
ASSETS = 'assets'
PREFIX = 'lv1_'
Y0, Y1 = 60, 165          # terrain band used for alignment (vis coords)
MAX_SHIFT = 12
BALL_X0, BALL_X1 = 135, 185   # ball exclusion zone (320-wide vis coords)

# ---------------------------------------------------------------- load frames

frames = sorted(f for f in os.listdir(REF)
                if f.startswith(PREFIX) and f.endswith('.bmp'))
if not frames:
    sys.exit('no lv1_*.bmp frames in reference/')
print(f'{len(frames)} frames')

imgs = []   # (game_frame, w, h, bpp, buf)
for f in frames:
    gf = int(f[len(PREFIX):-len('.bmp')])
    w, h, bpp, buf = c.decode(os.path.join(REF, f))
    imgs.append((gf, w, h, bpp, buf))
W, H, BPP = imgs[0][1], imgs[0][2], imgs[0][3]
SCALE = W / 320.0
bx0, bx1 = int(BALL_X0 * SCALE), int(BALL_X1 * SCALE)
print(f'{W}x{H} bpp={BPP} scale={SCALE} ball-exclusion x[{bx0},{bx1}]')

def band_of(img):
    _, w, h, bpp, buf = img
    out = bytearray()
    for y in range(Y0, min(Y1, h)):
        row = (y * w) * bpp
        out += buf[row:row + w * bpp]
    return w, out

def best_shift(a, b):
    """b shifted left by dx best matches a; ball columns excluded from error."""
    wa, ba = a; wb, bb = b
    best = (0, 1e9)
    for dx in range(0, MAX_SHIFT + 1):
        n = 0; tot = 0
        for x in range(dx, wa):
            if bx0 <= x < bx1:
                continue
            o1 = x * 3; o2 = (x - dx) * 3
            d = abs(ba[o1]-bb[o2]) + abs(ba[o1+1]-bb[o2+1]) + abs(ba[o1+2]-bb[o2+2])
            tot += d; n += 1
        if n and tot / n < best[1]:
            best = (dx, tot / n)
    return best

# ------------------------------------------------------------------- align

bands = []
for im in imgs:
    bands.append(band_of(im))

offsets = [0]        # cumulative world-x of each frame's vis x=0
scores = [0.0]
zero_streak = 0
edge_idx = len(imgs) - 1
for i in range(1, len(imgs)):
    dx, sc = best_shift(bands[i-1], bands[i])
    offsets.append(offsets[-1] + dx)
    scores.append(sc)
    if dx == 0 and sc < 1.0:
        zero_streak += 1
    else:
        zero_streak = 0
    if zero_streak >= 25:
        edge_idx = max(0, i - 24)   # last frame before the frozen streak
        break

total_w = offsets[edge_idx] + W
print(f'aligned {edge_idx+1} frames, total width {total_w} px')
bad = [(i, offsets[i], scores[i]) for i in range(edge_idx + 1) if scores[i] > 2.0]
if bad:
    print('WARNING low-confidence alignments (score>2):')
    for i, off, sc in bad:
        print(f'  frame {imgs[i][0]} off {off} score {sc:.2f}')

# ------------------------------------------------------------------- stitch

# 24-bit PNG writer (zlib + struct, stdlib only)
import zlib, struct

def write_png(path, w, h, rgb_rows):
    """rgb_rows: list of h bytearrays, each w*3 bytes."""
    raw = bytearray()
    for row in rgb_rows:
        raw += b'\x00'
        raw += row
    def chunk(tag, data):
        cdat = struct.pack('>I', len(data)) + tag + data
        cdat += struct.pack('>I', zlib.crc32(tag + data) & 0xffffffff)
        return cdat
    png = b'\x89PNG\r\n\x1a\n'
    png += chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0))
    png += chunk(b'IDAT', zlib.compress(bytes(raw), 6))
    png += chunk(b'IEND', b'')
    open(path, 'wb').write(png)

strip = [bytearray(total_w * 3) for _ in range(H)]
filled = bytearray(total_w)
for i in range(edge_idx + 1):
    off = offsets[i]
    _, w, h, bpp, buf = imgs[i]
    for y in range(h):
        src = y * w * bpp
        dst = off * 3
        for x in range(w):
            so = src + x * bpp
            do = dst + x * 3
            r, g, b = buf[so], buf[so+1], buf[so+2]
            if r or g or b:          # non-black wins: preserve earlier frames' terrain
                strip[y][do:do+3] = bytes((r, g, b))
    for x in range(w):
        filled[off + x] = 1

missing = filled.count(0)
print(f'stitched {total_w}x{H}; {missing} columns never filled')

os.makedirs(ASSETS, exist_ok=True)
strip_path = os.path.join(ASSETS, 'terrain_level1.png')
write_png(strip_path, total_w, H, strip)
print(f'-> {strip_path} ({os.path.getsize(strip_path)} bytes)')

# ---------------------------------------------------------------- heightmap

def is_terrainish(r, g, b):
    lum = (r * 299 + g * 587 + b * 114) // 1000
    greyish = abs(r - g) < 24 and abs(g - b) < 24 and abs(r - b) < 24
    return greyish and 40 <= lum <= 200

heightmap = []
for x in range(total_w):
    top = None
    if filled[x]:
        run = 0
        for y in range(Y0, H):
            o = x * 3
            r, g, b = strip[y][o], strip[y][o+1], strip[y][o+2]
            if is_terrainish(r, g, b):
                run += 1
                if run == 3:            # require 3 consecutive rows
                    top = y - 2
                    break
            else:
                run = 0
    heightmap.append(top if top is not None else 0)

# median-smooth isolated spikes (ghost columns), keep a flag list
def med(a, i, k=4):
    lo, hi = max(0, i - k), min(len(a), i + k + 1)
    vals = sorted(v for v in a[lo:hi] if v)
    return vals[len(vals) // 2] if vals else 0

smoothed = []
ghosts = []
for x in range(total_w):
    v = heightmap[x]
    m = med(heightmap, x)
    if v and abs(v - m) > 12:
        ghosts.append(x)
        smoothed.append(m)
    else:
        smoothed.append(v)
heightmap = smoothed
print(f'heightmap: {total_w} entries, {len(ghosts)} ghost columns smoothed')

# ------------------------------------------------------------ emit level1.rs

def fmt_runlist(vals):
    """RLE-encode: (value, count) pairs, emitted as (val, count) tuples."""
    out = []
    cur = vals[0]; n = 1
    for v in vals[1:]:
        if v == cur:
            n += 1
        else:
            out.append((cur, n)); cur = v; n = 1
    out.append((cur, n))
    return out

runs = fmt_runlist(heightmap)
lines = []
lines.append('// Generated by tools/trace_terrain.py — do not edit by hand.')
lines.append('// Level 1 terrain: one ground-top Y per pixel column of the')
lines.append('// stitched strip (assets/terrain_level1.png), 320x200 screen')
lines.append('// coordinates. 0 = no terrain detected at that column.')
lines.append(f'pub static WIDTH_PX: u32 = {total_w};')
lines.append('')
# full literal, 16 per line
flat = []
for val, n in runs:
    flat.extend([val] * n)
lines.append('/// Ground-top Y per strip column (320x200 screen coords).')
lines.append(f'/// {len(runs)} RLE runs; 0 = no terrain detected at that column.')
lines.append('pub static HEIGHTMAP: &[u16] = &[')
for i in range(0, len(flat), 16):
    lines.append('    ' + ', '.join(str(v) for v in flat[i:i+16]) + ',')
lines.append('];')

src = '\n'.join(lines) + '\n'
rs_path = os.path.join('src', 'levels', 'level1.rs')
os.makedirs(os.path.dirname(rs_path), exist_ok=True)
open(rs_path, 'w').write(src)
print(f'-> {rs_path} ({os.path.getsize(rs_path)} bytes, {len(flat)} entries)')

# ------------------------------------------------------------------- report

rep = ['# Level 1 terrain trace report', '']
rep.append(f'* frames used: {edge_idx+1} of {len(imgs)}')
rep.append(f'* strip: {total_w} x {H} px -> `{strip_path}`')
rep.append(f'* heightmap: {total_w} entries; {len(ghosts)} ghost columns smoothed')
rep.append(f'* unfilled columns: {missing}')
rep.append(f'* alignment scores > 2.0: {len(bad)}')
rep.append('')
rep.append('## Per-frame alignment')
rep.append('')
rep.append('| frame | game frame | offset | shift | score |')
rep.append('|---|---|---|---|---|')
for i in range(edge_idx + 1):
    rep.append(f'| {i} | {imgs[i][0]} | {offsets[i]} | '
               f'{offsets[i] - (offsets[i-1] if i else 0)} | {scores[i]:.2f} |')
open('reference/terrain_report.md', 'w').write('\n'.join(rep) + '\n')
print('-> reference/terrain_report.md')