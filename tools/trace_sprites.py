"""Trace sprites from VICE BMP captures + extract font from CHARGEN ROM.

Crops every sprite pixel-exact from reference BMPs, extracts 8×8 glyphs from
the VICE C64 CHARGEN ROM, packs both into PNG atlases, and emits
``src/spr_rects.rs`` with the rect table consumed by ``src/assets.rs``.

Usage::

    python3 tools/trace_sprites.py            # trace + pack + emit
    python3 tools/trace_sprites.py --validate # also diff font vs to.bmp
"""
import sys
import os
import struct
import zlib

sys.path.insert(0, os.path.dirname(__file__))
from capture import decode_bmp

ROOT = os.path.join(os.path.dirname(__file__), '..')
REF = os.path.join(ROOT, 'reference')
ASSETS = os.path.join(ROOT, 'assets')
SRC = os.path.join(ROOT, 'src')
CHARGEN = '/opt/homebrew/Cellar/vice/3.10/share/vice/C64/chargen-901225-01.bin'

# ---------------------------------------------------------------------------
# PNG writer (stdlib zlib, same as .tmp/crop.py)
# ---------------------------------------------------------------------------

def _chunk(typ: bytes, data: bytes) -> bytes:
    return struct.pack('>I', len(data)) + typ + data + struct.pack('>I', zlib.crc32(typ + data))


def write_png(path: str, w: int, h: int, px: bytearray):
    raw = bytearray()
    for y in range(h):
        raw.append(0)
        raw += px[y * w * 3:(y + 1) * w * 3]
    ihdr = struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0)
    png = (b'\x89PNG\r\n\x1a\n' + _chunk(b'IHDR', ihdr)
           + _chunk(b'IDAT', zlib.compress(bytes(raw), 6)) + _chunk(b'IEND', b''))
    with open(path, 'wb') as f:
        f.write(png)


# ---------------------------------------------------------------------------
# Sprite definitions
# ---------------------------------------------------------------------------
# (name, source_bmp, bmp_x, bmp_y, bmp_w, bmp_h)

SPRITE_SPECS = [
    ('wizball',       'bfire_000.bmp',  182,  69,  20,  19),
    ('cat',           'bfire_000.bmp',  164,  83,  14,  12),
    # HUD icons (7 slots, 22×20 each, bmp y=11)
    ('hud_icon_0',    'lv1_00060.bmp',   98,  11,  22,  20),
    ('hud_icon_1',    'lv1_00060.bmp',  126,  11,  22,  20),
    ('hud_icon_2',    'lv1_00060.bmp',  154,  11,  22,  20),
    ('hud_icon_3',    'lv1_00060.bmp',  182,  11,  22,  20),
    ('hud_icon_4',    'lv1_00060.bmp',  210,  11,  22,  20),
    ('hud_icon_5',    'lv1_00060.bmp',  238,  11,  22,  20),
    ('hud_icon_6',    'lv1_00060.bmp',  266,  11,  22,  20),
    # Enemies & obstacles
    ('enemy_planet',  'lv1_00060.bmp',  241,  59,  38,  24),
    ('rocket',        'lv1_00060.bmp',   91,  60,  20,  30),
    # Cauldrons
    ('cauldron',      'lv1_00060.bmp',   55, 182,  76,  28),
    ('cauldron_icon', 'lv1_00060.bmp',  138, 233,  24,  21),
    # Title lettering (7 decorative glyphs)
    ('title_0',       'title.bmp',       80,  46,  32,  16),
    ('title_1',       'title.bmp',      116,  46,  28,  16),
    ('title_2',       'title.bmp',      148,  46,  28,  16),
    ('title_3',       'title.bmp',      178,  46,  30,  16),
    ('title_4',       'title.bmp',      212,  46,  28,  16),
    ('title_5',       'title.bmp',      244,  46,  28,  16),
    ('title_6',       'title.bmp',      276,  46,  28,  16),
]

# ---------------------------------------------------------------------------
# Font
# ---------------------------------------------------------------------------

FONT_CHARS = (
    list('ABCDEFGHIJKLMNOPQRSTUVWXYZ')
    + list('0123456789')
    + [' ']
    + list('!\"#$%&\'()*+,-./:;<=>?@[\\]^_')
)


def char_to_sc(c: str) -> int:
    """ASCII char → C64 screen code.  A-Z map to 1-26; everything else is identity."""
    o = ord(c)
    if 65 <= o <= 90:
        return o - 64
    return o


# ---------------------------------------------------------------------------
# Crop sprites from BMPs
# ---------------------------------------------------------------------------

def crop_sprites():
    """Return list of (name, w, h, rgb_bytearray)."""
    cache: dict[str, tuple[int, int, bytearray]] = {}
    results = []
    for name, src, bx, by, bw, bh in SPRITE_SPECS:
        if src not in cache:
            path = os.path.join(REF, src)
            W, H, _, px = decode_bmp(path)
            cache[src] = (W, H, px)
        W, H, px = cache[src]
        rgb = bytearray(bw * bh * 3)
        for y in range(bh):
            sy = by + y
            for x in range(bw):
                sx = bx + x
                so = (sy * W + sx) * 3
                do = (y * bw + x) * 3
                rgb[do:do + 3] = px[so:so + 3]
        results.append((name, bw, bh, rgb))

    # Derive wizball_squash: take top 14 rows of the normal 20×19 frame.
    # (Placeholder until a live VICE capture provides the real squash graphic.)
    for i, (name, w, h, rgb) in enumerate(results):
        if name == 'wizball':
            sw, sh = 20, 14
            sq = bytearray(sw * sh * 3)
            for y in range(sh):
                for x in range(sw):
                    sq[(y * sw + x) * 3:(y * sw + x) * 3 + 3] = \
                        rgb[(y * w + x) * 3:(y * w + x) * 3 + 3]
            results.insert(i + 1, ('wizball_squash', sw, sh, sq))
            break

    # Bullet: 2×2 white dot (programmatic — detected via frame diffs).
    bullet = bytearray(2 * 2 * 3)
    for i in range(4):
        bullet[i * 3] = 255
        bullet[i * 3 + 1] = 255
        bullet[i * 3 + 2] = 255
    results.insert(2, ('bullet', 2, 2, bullet))

    return results


# ---------------------------------------------------------------------------
# Shelf-pack sprites into one atlas
# ---------------------------------------------------------------------------

def pack_sprites(sprites, pad=1, atlas_w=256):
    """Shelf-pack.  Returns (atlas_w, atlas_h, atlas_rgb, rects)."""
    shelves: list[list] = []  # [y, height, x_cursor]
    placements = []

    for name, w, h, _ in sprites:
        placed = False
        for shelf in shelves:
            if shelf[2] + w + pad <= atlas_w and h <= shelf[1]:
                placements.append((name, shelf[2], shelf[0], w, h))
                shelf[2] += w + pad
                placed = True
                break
        if not placed:
            sy = sum(s[1] + pad for s in shelves)
            shelves.append([sy, h, 0])
            placements.append((name, 0, sy, w, h))
            shelves[-1][2] = w + pad

    atlas_h = sum(s[1] + pad for s in shelves) if shelves else 0
    atlas = bytearray(atlas_w * atlas_h * 3)

    for (name, px, py, pw, ph), (_, _, _, rgb) in zip(placements, sprites):
        for y in range(ph):
            for x in range(pw):
                so = (y * pw + x) * 3
                do = ((py + y) * atlas_w + (px + x)) * 3
                atlas[do:do + 3] = rgb[so:so + 3]

    rects = [(n, float(px), float(py), float(pw), float(ph))
             for n, px, py, pw, ph in placements]
    return atlas_w, atlas_h, atlas, rects


# ---------------------------------------------------------------------------
# Font: extract glyphs from CHARGEN ROM
# ---------------------------------------------------------------------------

def extract_font():
    """Return dict char → 8×8 rgb (white on black)."""
    with open(CHARGEN, 'rb') as f:
        rom = f.read()
    glyphs = {}
    for c in FONT_CHARS:
        sc = char_to_sc(c)
        rgb = bytearray(8 * 8 * 3)
        for r in range(8):
            byte = rom[sc * 8 + r]
            for col in range(8):
                if byte & (1 << (7 - col)):
                    o = (r * 8 + col) * 3
                    rgb[o] = 255
                    rgb[o + 1] = 255
                    rgb[o + 2] = 255
        glyphs[c] = rgb
    return glyphs


def pack_font(glyphs, cols=16):
    """Grid-pack font glyphs.  Returns (atlas_w, atlas_h, atlas_rgb, rects)."""
    chars = list(glyphs.keys())
    n = len(chars)
    rows = (n + cols - 1) // cols
    atlas_w = cols * 8
    atlas_h = rows * 8
    atlas = bytearray(atlas_w * atlas_h * 3)
    rects = []
    for i, c in enumerate(chars):
        col, row = i % cols, i // cols
        px, py = col * 8, row * 8
        rgb = glyphs[c]
        for y in range(8):
            for x in range(8):
                so = (y * 8 + x) * 3
                do = ((py + y) * atlas_w + (px + x)) * 3
                atlas[do:do + 3] = rgb[so:so + 3]
        rects.append((c, float(px), float(py), 8.0, 8.0))
    return atlas_w, atlas_h, atlas, rects


# ---------------------------------------------------------------------------
# Emit src/spr_rects.rs
# ---------------------------------------------------------------------------

def _rust_str(c: str) -> str:
    return c.replace('\\', '\\\\').replace('"', '\\"')


def emit_rust(sprite_rects, font_rects, path):
    lines = [
        '// Auto-generated by tools/trace_sprites.py — do not edit.',
        '// Sprite and font atlas rect table.',
        '',
        '/// Sprite rects: (name, [x, y, w, h]) in sprites.png pixel coordinates.',
        'pub static SPR_RECTS: &[(&str, [f32; 4])] = &[',
    ]
    for name, x, y, w, h in sprite_rects:
        lines.append(f'    ("{name}", [{x:.1f}, {y:.1f}, {w:.1f}, {h:.1f}]),')
    lines.append('];')
    lines.append('')
    lines.append('/// Font glyph rects: (char, [x, y, w, h]) in font.png pixel coordinates.')
    lines.append('pub static FONT_RECTS: &[(&str, [f32; 4])] = &[')
    for c, x, y, w, h in font_rects:
        lines.append(f'    ("{_rust_str(c)}", [{x:.1f}, {y:.1f}, {w:.1f}, {h:.1f}]),')
    lines.append('];')
    lines.append('')
    with open(path, 'w') as f:
        f.write('\n'.join(lines))


# ---------------------------------------------------------------------------
# Font validation against to.bmp
# ---------------------------------------------------------------------------

def validate_font():
    """Trace 8×8 cells from to.bmp DOCUMENTS screen, diff against CHARGEN ROM."""
    path = os.path.join(REF, 'to.bmp')
    if not os.path.exists(path):
        print('validate: to.bmp not found, skipping')
        return
    W, H, _, px = decode_bmp(path)
    with open(CHARGEN, 'rb') as f:
        rom = f.read()

    def trace(cx, cy):
        bits = []
        for r in range(8):
            row = 0
            for c in range(8):
                o = ((cy + r) * W + (cx + c)) * 3
                if px[o] > 30 or px[o + 1] > 30 or px[o + 2] > 30:
                    row |= (1 << (7 - c))
            bits.append(row)
        return bits

    def best(bits):
        b = (999, -1)
        for sc in range(256):
            d = sum(bin(x ^ rom[sc * 8 + r]).count('1') for r, x in enumerate(bits))
            if d < b[0]:
                b = (d, sc)
        return b

    total_diff = 0
    count = 0
    # Scan text lines at y=52,68,84,100 (char-row aligned from bmp y=36+8n)
    for base_y in (52, 68, 84, 100):
        for cx in range(80, 248, 8):
            bits = trace(cx, base_y)
            # Skip if all-black (space or empty)
            if all(b == 0 for b in bits):
                continue
            d, sc = best(bits)
            total_diff += d
            count += 1
            if d <= 2:
                mark = 'OK'
            elif d <= 10:
                mark = '~'
            else:
                mark = '!!'
            print(f'  ({cx:3d},{base_y}) sc={sc:3d} diff={d:2d} {mark}')
    if count:
        print(f'  avg diff: {total_diff / count:.1f} bits/glyph over {count} cells')


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------

def main():
    validate = '--validate' in sys.argv

    os.makedirs(ASSETS, exist_ok=True)

    # 1. Crop sprites
    sprites = crop_sprites()
    print(f'Cropped {len(sprites)} sprites:')
    for name, w, h, _ in sprites:
        print(f'  {name:16s} {w:2d}×{h:2d}')

    # 2. Pack sprite atlas
    aw, ah, atlas, sprite_rects = pack_sprites(sprites)
    sp_path = os.path.join(ASSETS, 'sprites.png')
    write_png(sp_path, aw, ah, atlas)
    print(f'\nSprite atlas: {aw}×{ah} → {sp_path}')

    # 3. Extract + pack font
    glyphs = extract_font()
    print(f'Font: {len(glyphs)} glyphs')
    fw, fh, fatlas, font_rects = pack_font(glyphs)
    fn_path = os.path.join(ASSETS, 'font.png')
    write_png(fn_path, fw, fh, fatlas)
    print(f'Font atlas: {fw}×{fh} → {fn_path}')

    # 4. Emit Rust
    rs_path = os.path.join(SRC, 'spr_rects.rs')
    emit_rust(sprite_rects, font_rects, rs_path)
    print(f'Rust table: {len(sprite_rects)} sprites + {len(font_rects)} glyphs → {rs_path}')

    # 5. Validate font (optional)
    if validate:
        print('\nFont validation vs to.bmp:')
        validate_font()


if __name__ == '__main__':
    main()