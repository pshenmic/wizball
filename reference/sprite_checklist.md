# Sprite Checklist — Task 4

Every sprite to trace from VICE BMP captures, with source frame and bmp coordinates.
Visible-area offset: `vis = bmp − (32, 36)`.

## Ball

| Name | Size | Source | Bmp coords | Notes |
|------|------|--------|------------|-------|
| `wizball` | 20×19 | `bfire_000.bmp` | (182, 69) | Single graphic, no rotation frames. Dithered green face. |
| `wizball_squash` | 20×14 | **MISSING** | — | Documented in measurements.md (frames 25/153, bounce2 rest) but absent from all BMP captures. Needs live VICE capture or programmatic derivation from normal frame. |

## Catelite

| Name | Size | Source | Bmp coords | Notes |
|------|------|--------|------------|-------|
| `cat` | 14×12 | `bfire_000.bmp` | (164, 83) | Single graphic, 86 green pixels. Companion that follows/steers with FIRE+direction. |

## Bullet

| Name | Size | Source | Bmp coords | Notes |
|------|------|--------|------------|-------|
| `bullet` | 2×2 | `bfire_006.bmp` | (119, 69) | White dot. Detected via consecutive bfire frame diffs. |

## HUD Icons (7 weapon/companion slots)

Each 22×20 with white border + purple fill. Source: `lv1_00060.bmp`, bmp y=11.

| Name | Bmp x | Icon |
|------|-------|------|
| `hud_icon_0` | 98 | Thrust (rocket) |
| `hud_icon_1` | 126 | Beam (zigzag) |
| `hud_icon_2` | 154 | Catelite (cat face) |
| `hud_icon_3` | 182 | Blazers (crown) |
| `hud_icon_4` | 210 | Wiz-spray (bottle with spray) |
| `hud_icon_5` | 238 | Spray (bottle) |
| `hud_icon_6` | 266 | Shield (cloud/crescent) |

## Enemies & Obstacles (level 1)

| Name | Size | Source | Bmp coords | Notes |
|------|------|--------|------------|-------|
| `enemy_planet` | 38×24 | `lv1_00060.bmp` | (241, 59) | Ring-planet enemy. Two instances in lv60 at (241,59) and (161,139). |
| `rocket` | 20×30 | `lv1_00060.bmp` | (91, 60) | Obstacle rocket. |

## Cauldrons

| Name | Size | Source | Bmp coords | Notes |
|------|------|--------|------------|-------|
| `cauldron` | 88×30 | `lv1_00060.bmp` | (56, 182) | World cauldron. ~84×24 white radial pot with dark mouth and shadow; padded to 88×30. |
| `cauldron_icon` | 24×21 | `lv1_00060.bmp` | (138, 233) | Bottom-row cauldron counter icon. Four at y=233, x=[138,180,222,284]. Plus 12×14 at (82,237). |

## Title Lettering

7 decorative gold glyphs from `title.bmp`, bmp y=46.

| Name | Bmp x | Size |
|------|-------|------|
| `title_0` | 80 | 32×16 |
| `title_1` | 116 | 28×16 |
| `title_2` | 148 | 28×16 |
| `title_3` | 178 | 30×16 |
| `title_4` | 212 | 28×16 |
| `title_5` | 244 | 28×16 |
| `title_6` | 276 | 28×16 |

## Font

8×8 glyphs from VICE CHARGEN ROM: `/opt/homebrew/Cellar/vice/3.10/share/vice/C64/chargen-901225-01.bin` (4096 bytes; first 2048 = upper character set, 256 glyphs × 8 bytes).

Screen-code mapping: `sc = ord(c)` for space/digits/punctuation; `sc = ord(c) − 64` for A–Z.

Charset for `font.png`: A–Z, 0–9, space, and punctuation `! " # $ % & ' ( ) * + , - . / : ; < = > ? @ [ ] _ ← ↑`.

Verified against `to.bmp` DOCUMENTS screen (grey 149,149,149 text on black). Minor sub-pixel rendering differences expected (~5-10 bits per glyph) due to VICE rasterization vs ROM source.

## Missing / Future

| Name | Status | Notes |
|------|--------|-------|
| `wizball_squash` | Missing from captures | 20×14. Derive from normal frame (remove bottom 5 rows, compress) or capture live via VICE. |
| `droplet` | Not yet traced | Paint droplet from Catelite. Will trace from gameplay captures in Task 7. |
| `pearl` | Not yet traced | Pearl/enemy drop. Will trace from gameplay captures in Task 7. |
| `bubble` | Not yet traced | Enemy bubble attack. Will trace from gameplay captures in Task 7. |