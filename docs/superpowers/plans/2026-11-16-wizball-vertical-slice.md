# Wizball Vertical Slice Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A playable, pixel-exact slice of the Wizball remake — title screen, level 1 with all three color phases (bounce/spin physics, shooting, paint collection via Catellite, cauldron mixing, landscape repaint), scoring/lives/game-over — running on macOS and cross-building to a Windows exe.

**Architecture:** Pure simulation core (`step_game` over plain structs, fixed 50 Hz) with a thin macroquad render layer reading state. All constants and art come from a VICE reference library captured from the supplied `Wizball.d64` (screenshots + audio only — never bytes from the binary). Assets are PNGs embedded via `include_bytes!`.

**Tech Stack:** Rust (edition 2021), macroquad 0.4.16 (only dependency), Python 3 (stdlib only) for capture/trace tools, VICE 3.10 (`x64sc`), mingw-w64 for `x86_64-pc-windows-gnu`.

**Spec:** `docs/superpowers/specs/2026-11-16-wizball-remake-design.md`

**Scope note:** This is Plan 1 of the remake. Shop/pearls-spending, tubes/travel, levels 2–8, bonus waves, lair/Wiz-Perk, ending, 2P team mode, and the fidelity audit are later plans — they reuse the reference pipeline this plan builds and capture their own level data first. Pearls exist in this slice as score pickups only (100 pts); the shop that spends them is deferred, explicitly, not mocked.

## Global Constraints

- macroquad **0.4.16** is the only Rust dependency. Python tools: stdlib only.
- Internal resolution **320×200**, C64 16-color palette, **fixed 50 Hz** simulation (accumulator loop), nearest-neighbor **integer** upscaling, letterboxed.
- **Pixel-exact art**: every sprite/terrain/font pixel traced from VICE captures. No extraction of code/graphics bytes from the d64 or from emulator memory. **Exception (user-approved 2026-11-17):** cycle-stamped SID-write logs from VICE's dump device are approved music reference data (the audio equivalent of pixel tracing) — position/timing register reads for measurements are likewise permitted.
- Audio: SID-style synthesis rendered to **mono 22.05 kHz** PCM WAV in memory; no samples from the original. Tunes/SFX transcribed note-exact from SID logs, A/B-verified against VICE WAV recordings.
- Deliverable builds: `cargo build --release` (mac) and `cargo build --release --target x86_64-pc-windows-gnu` (single exe, assets embedded).
- No mocks/placeholders in the product path. `cargo clippy` clean. All UI text English.
- Reference material lives in `reference/` (never shipped, never embedded). Shipped assets live in `assets/`.
- Commit steps: execute only if the user approved per-task commits at handoff; otherwise skip the commit step and leave changes in the working tree.

## Review Focus

1. **Window resize / odd resolutions** — pixels stay square and crisp at any window size; `fit_scale` never produces fractional scaling or a zero-size viewport (Task 1 tests).
2. **Conflicting keyboard input** — left+right held together, fire+direction during cat control: deterministic, no jitter, matches joystick semantics (Task 5 tests).
3. **Droplets at terrain extremes** — droplets landing on steep slopes or near level edges rest on the ground, never fall through or leave the world (Task 8 tests).
4. **Wrong/overfull cauldron mixes** — excess or wrong-primary paint never completes a phase; overflow follows the original's observed behavior (Task 9 tests).
5. **Death at transition frames** — dying on the same frame a phase completes, or while controlling the cat, decrements lives exactly once and never wedges the state machine (Task 11 tests).

---

### Task 1: Project skeleton, pixel pipeline, cross-build proof

**Files:**
- Create: `Cargo.toml`, `.cargo/config.toml`, `.gitignore`, `src/main.rs`, `src/palette.rs`, `src/video.rs`

**Interfaces:**
- Produces: `palette::C64: [Color; 16]` (macroquad `Color`), index consts `palette::{BLACK, WHITE, RED, CYAN, PURPLE, GREEN, BLUE, YELLOW, ORANGE, BROWN, LIGHT_RED, DARK_GREY, GREY, LIGHT_GREEN, LIGHT_BLUE, LIGHT_GREY}`; `video::{SCREEN_W: u32 = 320, SCREEN_H: u32 = 200, fit_scale(sw: f32, sh: f32) -> (u32, f32, f32)}` returning `(integer_scale, offset_x, offset_y)`; `video::Frame` owning the `RenderTarget` + cameras with `Frame::new()`, `Frame::begin(&self)` (sets 320×200 camera), `Frame::present(&self)` (draws target texture letterboxed to window).

- [ ] **Step 1: Init repo and Cargo project**

`git init` (workspace is not yet a repo). `Cargo.toml`: package `wizball`, edition 2021, `[dependencies] macroquad = "=0.4.16"`, `[profile.release] lto = true, strip = true`. `.gitignore`: `/target`, `/.tmp`, `/reference`. `.cargo/config.toml`:

```toml
[target.x86_64-pc-windows-gnu]
linker = "x86_64-w64-mingw32-gcc"
```

- [ ] **Step 2: Write failing tests for palette and fit_scale**

In `src/palette.rs` `#[cfg(test)]`: assert all 16 Pepto RGB triples, e.g. `C64[2]` = rgb(0x88,0x39,0x32), `C64[6]` = rgb(0x40,0x31,0x8D), `C64[13]` = rgb(0x94,0xE0,0x89) (full table: 000000, FFFFFF, 883932, 67B6BD, 8B3F96, 55A049, 40318D, BFCE72, 8B5429, 574200, B86962, 505050, 787878, 94E089, 7869C4, 9F9F9F). These are provisional — Task 2 reconciles against VICE and updates both table and test if VICE differs.

In `src/video.rs` tests: `fit_scale(1920.,1080.) == (5, 160., 40.)`; `fit_scale(320.,200.) == (1, 0., 0.)`; `fit_scale(100.,100.) == (1, 0., 0.)` (never below 1, offsets clamped ≥ 0); `fit_scale(640.,480.) == (2, 0., 40.)`.

- [ ] **Step 3: Run tests, verify they fail** — `cargo test` → compile error (items missing).

- [ ] **Step 4: Implement palette, video, main**

`fit_scale`: `scale = floor(min(sw/320, sh/200)).max(1)`, offsets = `(sw - 320*scale)/2` etc., clamped ≥ 0. `Frame::new` uses `render_target(320, 200)`, `texture.set_filter(FilterMode::Nearest)`, `Camera2D::from_display_rect(Rect::new(0.,0.,320.,200))` with `render_target` set. `present`: `set_default_camera()`, clear black, `draw_texture_ex` with `dest_size: vec2(320*scale, 200*scale)` at offsets. `main.rs`: `#[macroquad::main(window_conf)]` (title "Wizball", 960×600, `high_dpi: true`), fixed-50 Hz accumulator loop (algorithm below), renders a 16-color bar test pattern via `Frame`.

```rust
let mut acc = 0.0;
loop {
    acc += get_frame_time().min(0.25);
    while acc >= 1.0 / 50.0 { /* simulation step goes here in Task 11 */ acc -= 1.0 / 50.0; }
    // render
    next_frame().await;
}
```

- [ ] **Step 5: Verify** — `cargo test` PASS; `cargo clippy` clean; `cargo run` shows 16 crisp color bars, resize keeps pixels square; `cargo build --release --target x86_64-pc-windows-gnu` produces `target/x86_64-pc-windows-gnu/release/wizball.exe`.

- [ ] **Step 6: Commit** (if approved) — `git add -A && git commit -m "feat: project skeleton, 320x200 pixel pipeline, Windows cross-build"`

---

### Task 2: VICE reference — boot, capture pipeline, palette reconciliation, measurements

**Files:**
- Create: `tools/capture.py`, `reference/` (captures), `reference/measurements.md`
- Modify: `src/palette.rs` (only if VICE palette differs from Pepto)

**Interfaces:**
- Produces: `tools/capture.py` CLI: `python3 tools/capture.py shot <name>` (screenshot → `reference/<name>.png`), `python3 tools/capture.py rec <name> <seconds>` (WAV → `reference/<name>.wav`), `python3 tools/capture.py mon "<command>"` (arbitrary monitor command, prints reply). Persistent emulator session managed by the script (launch once, reuse). `reference/measurements.md`: bounce period (frames), apex height (px), drift px/frame at full spin, scroll px/frame, ball sprite size, level-1 ground baseline.

- [ ] **Step 1: Prove scripted boot + screenshot**

Launch: `x64sc -autostart Wizball.d64 -autostart-warp -remotemonitor -remotemonitoraddress 127.0.0.1:6510 -joydev1 2 -joydev2 3 -soundrecdev wav -soundrecarg reference/boot.wav +confirmonexit -saveres`. `capture.py` connects TCP 6510, sends `screenshot "reference/title.png"\n`, reads reply. (If the crack intro requires a keypress to reach the title, send it via monitor `keybuf` or `-keybuf`; document what was needed in `measurements.md`.) Verify: `read_file reference/title.png` shows the Wizball title screen.

- [ ] **Step 2: Reconcile palette**

Sample the title capture's border/background pixels; compare against `palette::C64`. If VICE's output differs from Pepto, set VICE to the Pepto palette (video settings / external palette file) OR adopt VICE's actual 16 values into `palette.rs` + its test — the reference is authoritative. Verify: sampled pixels match `C64` exactly; `cargo test` PASS.

- [ ] **Step 3: Capture level 1 start + title audio**

Start game (monitor `keybuf` or keyset joystick), `shot level1_start`, `rec title_tune 60` (title music before starting), `rec game_tune 60` (in-game). Verify: PNG shows monochrome level-1 landscape + HUD; WAVs non-empty and audible.

- [ ] **Step 4: Measure physics from frame sequences**

Capture a burst of frames while the ball bounces in place (monitor `screenshot` in a loop with `next`/frame advance, or VICE event playback), and while holding right. Count frames between ground contacts, apex height, drift per frame, scroll per frame. Write all numbers to `reference/measurements.md`. Verify: document contains every named quantity with a number and the method used.

- [ ] **Step 5: Commit** (if approved) — `git add tools reference && git commit -m "feat: VICE capture pipeline, palette reconciliation, physics measurements"`

---

### Task 3: Level 1 terrain — scroll-frame capture, stitch, heightmap

**Files:**
- Create: `tools/trace_terrain.py`, `assets/terrain_level1.png`, `src/levels/mod.rs`, `src/levels/level1.rs`
- Modify: `reference/` (scroll frames)

**Interfaces:**
- Produces: `levels::LevelData { width_px: u32, heightmap: &'static [u16], terrain_png: &'static [u8] }`, `levels::LEVEL1: LevelData`, `levels::ground_y(level: &LevelData, x: f32) -> f32` (linear interp between heightmap entries, clamped to `[0, width_px-1]`). Heightmap: one ground-top Y per pixel column, in 320×200 screen coordinates. Color targets live separately in `paint::LEVEL1_TARGETS` (Task 9), indexed by phase.

- [ ] **Step 1: Capture level 1 across its full width**

Drive the ball left→right across level 1 (keyset joystick via monitor, or the crack's trainer options if they grant access — document which), capturing overlapping frames every ~160 px of scroll until the level's right edge. Verify: frame set covers start→end with ≥50% overlap; edges identifiable.

- [ ] **Step 2: Write failing heightmap tests**

In `src/levels/mod.rs` tests (using a small synthetic `LevelData`): `ground_y` interpolates midpoints, clamps below 0 and above `width_px-1`, returns exact entry values at integer columns.

- [ ] **Step 3: Run tests, verify fail** — `cargo test levels` → missing items.

- [ ] **Step 4: Implement stitch + trace + data**

`trace_terrain.py`: align scroll frames by cross-correlation of the terrain region (exclude HUD/sprites rows), stitch into one strip PNG `assets/terrain_level1.png` (full level width × 200), derive per-column ground-top Y → emit `src/levels/level1.rs` with `pub static HEIGHTMAP: [u16; N]` and `LEVEL1` const. Terrain keeps its monochrome grey shades (repaint is Task 11). Implement `ground_y`.

- [ ] **Step 5: Verify** — `cargo test` PASS; strip PNG opened via `read_file` shows continuous terrain, no seams or sprite ghosts; heightmap spot-checked at 5 columns against the PNG.

- [ ] **Step 6: Commit** (if approved) — `git add tools assets src/levels reference && git commit -m "feat: level 1 terrain strip and collision heightmap from reference"`

---

### Task 4: Sprites and font — trace atlas from reference

**Files:**
- Create: `tools/trace_sprites.py`, `assets/sprites.png`, `assets/font.png`, `src/assets.rs`
- Modify: `reference/` (sprite close-up captures)

**Interfaces:**
- Produces: `assets::load_sprites() -> Texture2D` and `assets::load_font() -> Texture2D` (from `include_bytes!`); `assets::spr(name: &str) -> Rect` — source rects from a **generated Rust table** `src/spr_rects.rs` (`pub static SPR_RECTS: &[(&str, [f32; 4])]`, emitted by the trace tool, included via `#[path]` mod); sprite names are strings like `"wizball_0"`, `"cat"`, `"bubble_0"`, `"droplet"`, `"pearl"`, `"cauldron"`, `"hud_icon_0"` — the full list = what level 1 + HUD actually show, enumerated from reference; `assets::draw_text(text: &str, x: f32, y: f32, color: Color)` and `assets::text_width(text: &str) -> f32` using the traced 8×8 C64 font (uppercase + digits + punctuation as seen in reference).

- [ ] **Step 1: Capture every distinct sprite**

From reference frames (and targeted captures: pause-free close-ups via monitor if needed), collect: all Wizball rotation frames, cat, bullet, each level-1 bubble/enemy type, droplet, pearl, cauldrons, HUD icons, title lettering, game-over text. Verify: a checklist file `reference/sprite_checklist.md` marks each with its source frame.

- [ ] **Step 2: Trace atlas + font**

`trace_sprites.py`: crop each sprite pixel-exact from captures (C64 sprites are 24×21; use actual observed sizes), pack into `assets/sprites.png`, and emit `src/spr_rects.rs` with the name→rect table; build `assets/font.png` (8×8 glyphs) from captured text. `src/assets.rs` embeds both PNGs via `include_bytes!` and looks up rects in the generated table. No serde, no runtime file IO.

- [ ] **Step 3: Write failing test** — `assets::spr` returns the generated-table rect for a known name and panics on unknown names; `text_width` = 8 px × char count.

- [ ] **Step 4: Run tests, verify fail; implement; verify pass** — `cargo test` PASS. Visual: temporary atlas-viewer mode in `main.rs` (behind `--atlas` arg) renders every sprite + a text sample; screenshot it, compare side-by-side with reference crops. Remove nothing — the viewer stays as a dev tool.

- [ ] **Step 5: Commit** (if approved) — `git add tools assets src/assets.rs reference && git commit -m "feat: pixel-exact sprite atlas and C64 font from reference"`

---

### Task 5: Input module

**Files:**
- Create: `src/input.rs`
- Modify: `src/main.rs` (wire reading into the loop)

**Interfaces:**
- Produces: `input::Joystick { left, right, up, down, fire: bool }` (Copy, Default); `input::KeyMap { left, right, up, down, fire: KeyCode }`; `input::P1: KeyMap` (arrows + Space; also accept LeftControl as fire alias), `input::P2: KeyMap` (WASD + Tab — defined now, used in a later plan); `input::joystick_from<F: Fn(KeyCode) -> bool>(is_down: F, map: &KeyMap) -> Joystick`; `input::read_p1() -> Joystick` (macroquad `is_key_down` closure over `P1`, fire = Space OR LeftControl).

- [ ] **Step 1: Write failing tests**

`joystick_from` with a fake key predicate: empty → all false; each mapped key sets exactly its bit; unmapped keys ignored; **left+right both held → both true in the raw Joystick** (cancellation is the consumer's job — physics treats opposing directions as neutral, tested in Task 6); fire alias handled in `read_p1`'s closure, tested via `joystick_from` with a combined predicate.

- [ ] **Step 2: Run, verify fail** — `cargo test input` → missing.

- [ ] **Step 3: Implement** — plain struct + table lookup, no state.

- [ ] **Step 4: Verify pass** — `cargo test` PASS, clippy clean.

- [ ] **Step 5: Commit** (if approved) — `git add src/input.rs src/main.rs && git commit -m "feat: keyboard joystick input for two ports"`

---

### Task 6: Ball physics

**Files:**
- Create: `src/physics.rs`
- Modify: `reference/measurements.md` (if a constant needs re-measuring — document)

**Interfaces:**
- Consumes: `input::Joystick`, `levels::ground_y`, measurements from Task 2.
- Produces: `physics::Ball { x, y, vx, vy, spin: f32, air_frames: u32 }`; `physics::consts::{GRAVITY, BOUNCE_VY, SPIN_ACCEL, SPIN_MAX, DRIFT_PER_SPIN, MAX_VX}` — **values copied from `reference/measurements.md`**, each with a comment citing the measurement; `physics::step_ball(b: &mut Ball, joy: Joystick, ground: f32)` — one 50 Hz frame: gravity, bounce on ground contact (vy = BOUNCE_VY), spin from left/right (opposing = no spin change), horizontal drift = spin × DRIFT_PER_SPIN clamped to MAX_VX, position integrate. X-clamping to level bounds is the caller's job (`game.rs`, Task 11) — `step_ball` is terrain-agnostic.

- [ ] **Step 1: Write failing tests**

With consts from measurements: ball at ground with vy=0 → after `step_ball` it is airborne with vy == BOUNCE_VY; free bounce returns to ground within `BOUNCE_PERIOD ± 1` frames (period derived from GRAVITY/BOUNCE_VY — assert the measured period); holding right 50 frames from rest → x increased, spin > 0, vx ≤ MAX_VX; left+right → spin unchanged from previous frame; apex height within ±2 px of measured apex.

- [ ] **Step 2: Run, verify fail** — `cargo test physics`.

- [ ] **Step 3: Implement** — semi-implicit Euler at fixed 50 Hz; ground contact when `y >= ground` and vy ≥ 0 → snap y, set vy = BOUNCE_VY (bounce is automatic, no input needed — matches original).

- [ ] **Step 4: Verify pass** — `cargo test` PASS. Visual: temporary arena in `main.rs` (flat ground at y=160, ball + joystick) — play it, compare bounce cadence/feel against the reference burst frames; screenshot.

- [ ] **Step 5: Commit** (if approved) — `git add src/physics.rs src/main.rs && git commit -m "feat: Wizball bounce/spin physics matched to reference measurements"`

---

### Task 7: Level scrolling and terrain rendering

**Files:**
- Create: `src/scroll.rs`
- Modify: `src/main.rs` (arena → real level 1 terrain render)

**Interfaces:**
- Consumes: `levels::{LevelData, ground_y, LEVEL1}`, `video::Frame`, `assets`.
- Produces: `scroll::Camera { x: f32 }`; `scroll::follow(cam: &mut Camera, ball_x: f32, level_width: u32)` — ball stays within the central dead-zone (dead-zone bounds measured from reference scroll behavior; document values in `measurements.md`), cam clamped to `[0, level_width - 320]`; `scroll::draw_terrain(frame_cam_x: f32, level: &LevelData)` — draws the strip with `source` rect offset (two `draw_texture_ex` calls at most).

- [ ] **Step 1: Write failing tests**

`follow`: ball centered → cam unchanged; ball past dead-zone right → cam moves so ball re-enters zone; cam never < 0 or > width−320; level narrower than 320 → cam 0.

- [ ] **Step 2: Run, verify fail; implement; verify pass** — `cargo test scroll` PASS.

- [ ] **Step 3: Visual verify** — run, drive ball across level 1: terrain scrolls smoothly, no seams, ball stands on the traced ground everywhere (spot-check 5 locations incl. slopes), HUD region not yet drawn. Screenshot mid-level; compare landscape against reference frames.

- [ ] **Step 4: Commit** (if approved) — `git add src/scroll.rs src/main.rs && git commit -m "feat: level 1 scrolling terrain with dead-zone camera"`

---

### Task 8: Bullets, enemies, droplets, pearls, scoring

**Files:**
- Create: `src/entities.rs`, `src/score.rs`, `src/paint.rs` (Primary enum only — cauldrons/mixing come in Task 9)
- Modify: `src/main.rs` (render entities in arena/level)

**Interfaces:**
- Consumes: `physics::Ball`, `levels::{ground_y, LevelData}`, `input::Joystick`, `assets::spr`.
- Produces (early, for droplet kinds): `paint::Primary { Red, Green, Blue }` (Copy, Eq).
- Produces: `entities::Rect { x, y, w, h }` + `entities::overlap(a, b) -> bool`; `entities::Bullet { x, y, vx }`, `entities::fire_bullet(bullets: &mut Vec<Bullet>, ball: &Ball, dir: f32)` (one shot per fire press edge, speed from reference); `entities::EnemyKind` (level-1 types only, enumerated from reference) + `entities::Enemy { kind, x, y, t: u32, alive }` + `entities::step_enemy(e: &mut Enemy, frame: u32)` (movement patterns encoded from reference observation — document each pattern in `measurements.md`); `entities::Droplet { kind: DropKind, x, y, vy, grounded }`, `enum DropKind { Paint(paint::Primary), Pearl }`; `entities::step_droplet(d: &mut Droplet, ground: f32)` (falls, rests on ground, never below); `entities::spawn_drops(drops: &mut Vec<Droplet>, e: &Enemy)` (paint color per enemy type from reference; pearl chance from reference); `score::Score { points: u32, lives: u8, next_extra: u32 }`, `score::ScoreEvent { Alien(u16), Pearl, Droplet, ColorCompleted, LevelCompleted }`, `score::award(s: &mut Score, ev: ScoreEvent)` — values: alien 10–500 (per-type table from reference), Pearl 100, Droplet 150, ColorCompleted 2000, LevelCompleted 7500, extra life every 100_000 (`next_extra` starts 100_000).

- [ ] **Step 1: Write failing tests**

`overlap`: touching edges, contained, disjoint. `fire_bullet`: direction sign, one per press edge (edge detection is caller's — test the spawn fn only). `step_droplet`: falls by gravity, rests exactly at ground, on slope uses `ground_y(x)`, at x=0 and x=width−1 stays in bounds. `award`: each event adds its exact value; crossing 100_000 grants +1 life and sets next_extra 200_000; two crossings in one award (huge alien value impossible — max 500 — so single-crossing only) handled.

- [ ] **Step 2: Run, verify fail** — `cargo test entities score`.

- [ ] **Step 3: Implement** — patterns as data-driven match on `EnemyKind` with parameters measured from reference; no RNG unless the original visibly randomizes (then seeded `macroquad::rand`, document).

- [ ] **Step 4: Verify pass + visual** — `cargo test` PASS; run level with enemies: shoot bubbles → droplets fall and rest, pearls appear, HUD-less score printed via dev overlay; compare enemy motion against reference frames.

- [ ] **Step 5: Commit** (if approved) — `git add src/entities.rs src/score.rs src/main.rs && git commit -m "feat: bullets, level-1 enemies, droplets, pearls, scoring"`

---

### Task 9: Catellite, paint collection, cauldrons, mixing

**Files:**
- Create: `src/cat.rs`
- Modify: `src/paint.rs` (add MixTarget, Cauldrons, mixing, LEVEL1_TARGETS), `src/entities.rs` (droplet pickup hook), `src/main.rs`

**Interfaces:**
- Consumes: `entities::{Droplet, DropKind, Rect, overlap}`, `input::Joystick`, `levels::LevelData`, `paint::Primary` (Task 8).
- Produces: `paint::MixTarget { red: u16, green: u16, blue: u16, c64_color: u8 }`; `paint::Cauldrons { red: u16, green: u16, blue: u16 }`; `paint::add_paint(c: &mut Cauldrons, p: Primary, amount: u16) -> bool` (false if it would overflow — overflow behavior per reference observation, documented); `paint::mix_ready(c: &Cauldrons, t: &MixTarget) -> bool` (exact quantities reached); `paint::LEVEL1_TARGETS: [MixTarget; 3]` — **quantities and result colors read from reference cauldron/HUD observation**, documented in `measurements.md`; `cat::Cat { x, y, carrying: Option<Primary>, active: bool }`; `cat::step_cat(cat: &mut Cat, joy: Joystick, drops: &mut Vec<Droplet>, cauldrons: &mut Cauldrons)` — 8-directional flight (speed from reference), on droplet overlap: remove droplet, carry to cauldron (auto-deliver per reference), `add_paint`; `cat::control_mode(fire_held: bool) -> ControlMode { Wiz, Cat }` — while fire held, joystick drives cat and Wiz is uncontrollable (still bounces).

- [ ] **Step 1: Write failing tests**

`add_paint` accumulates per primary, rejects overflow; `mix_ready` false for wrong quantities / wrong primary / partial, true at exact target; `LEVEL1_TARGETS` colors are valid C64 indices and distinct; `step_cat` moves in all 8 directions, picks up overlapping droplet (removed from vec), delivers to cauldrons, ignores pearls (pearls → score via Task 8 hook); `control_mode` returns Cat iff fire is held, Wiz otherwise.

- [ ] **Step 2: Run, verify fail** — `cargo test paint cat`.

- [ ] **Step 3: Implement** — cat starts active near the cauldrons (position from reference level-1 start frame).

- [ ] **Step 4: Verify pass + visual** — `cargo test` PASS; play: hold fire → cat flies, collects droplets, cauldron meters fill (dev overlay numbers), correct mix flags ready. Compare cat flight feel + cauldron HUD against reference.

- [ ] **Step 5: Commit** (if approved) — `git add src/paint.rs src/cat.rs src/entities.rs src/main.rs && git commit -m "feat: Catellite paint collection and cauldron mixing"`

---

### Task 10: SID-style audio — synth, tunes, SFX

**Files:**
- Create: `src/audio.rs`, `src/audio/tunes.rs`
- Modify: `src/main.rs` (start title/game music, hook SFX events)

**Interfaces:**
- Consumes: **SID-write logs** (`reference/sid_*.log`, cycle-stamped `<cycle> <reg> <value>` lines from VICE's dump device — user-approved note-exact reference), reference WAVs (`reference/title_tune.wav`, `reference/game_tune.wav`) for A/B verification, macroquad audio (`load_sound_from_bytes`, `play_sound`, `play_sound_once`, `PlaySoundParams`). Tooling prerequisite: capture.py keeps the dump log instead of discarding it (deferred tooling change, fold into this task).
- Produces: `enum audio::Waveform { Pulse(f32 /*duty*/), Saw, Triangle, Noise }`; `audio::Adsr { attack, decay, sustain, release: u8 }`; `audio::Note { voice: u8, start: f32, dur: f32, freq: f32, wave: Waveform, adsr: Adsr }` (seconds, Hz; up to 3 voices mixed); `audio::render_pcm(notes: &[Note], seconds: f32) -> Vec<i16>` (mono 22_050 Hz, deterministic); `audio::wav_bytes(pcm: &[i16]) -> Vec<u8>` (valid RIFF/WAVE header); `audio::load(pcm: &[i16]) -> Sound` (via `load_sound_from_bytes(&wav_bytes(pcm))`); `audio::tunes::{title, game} -> Vec<i16>` — transcribed note sequences from the reference recordings, loopable; `enum audio::SfxId { Shoot, Hit, Collect, Death, PhaseComplete }` + `audio::sfx(id: SfxId) -> Sound` (lazily rendered + cached).

- [ ] **Step 1: Write failing synth tests**

`wav_bytes`: header fields correct (RIFF, WAVE, fmt chunk 16-byte PCM mono 22050, data length = 2×samples). `render_pcm`: silence outside note spans; pulse wave at duty 0.5 alternates sign at the expected sample indices; triangle peaks at expected amplitude; ADSR attack ramps from 0; deterministic (same input → identical output).

- [ ] **Step 2: Run, verify fail; implement synth; verify pass** — `cargo test audio` PASS.

- [ ] **Step 3: Transcribe tunes + SFX**

Listen to reference WAVs, encode note sequences in `tunes.rs` (3 voices max, SID-style waveforms; filter/ring-mod approximations documented as simplified). Render, load, loop title music on the title screen and game music in play. SFX: synthesize shoot/hit/collect/death/phase-complete to match reference character. Verify: A/B listen against reference recordings; tunes recognizable, loops seamless (no click at loop point — check first/last samples).

- [ ] **Step 4: Commit** (if approved) — `git add src/audio.rs src/audio && git commit -m "feat: SID-style synth with transcribed Wizball tunes and SFX"`

---

### Task 11: Game state, scenes, HUD, repaint, phase chain

**Files:**
- Create: `src/game.rs`, `src/scenes/mod.rs`, `src/scenes/title.rs`, `src/scenes/playing.rs`, `src/scenes/gameover.rs`, `src/hud.rs`, `src/repaint.rs`
- Modify: `src/main.rs` (replace arena with full scene dispatch)

**Interfaces:**
- Consumes: everything above.
- Produces: `game::GameState { scene: Scene, ball, cat, enemies, droplets, bullets, cauldrons, score, phase: u8, cam, repaint }`, `enum Scene { Title, Playing, GameOver }`; `game::step_game(g: &mut GameState, joy: Joystick) -> Vec<GameEvent>` — pure 50 Hz step; `enum GameEvent { PhaseComplete(u8), LevelComplete, Death, GameOver, Sfx(audio::SfxId) }`; `game::new_game() -> GameState` (3 lives, level 1 phase 0); `repaint::Repaint { shades_done: u8 }` + `repaint::terrain_variant(level: &LevelData, done: u8) -> Texture2D` (CPU recolor of grey shades → completed target colors, cached; shade order and progression verified against reference); `hud::draw(score, lives, cauldrons, phase)` (pixel-exact layout from reference HUD captures); title scene: traced title art + "PRESS ENTER" handling (Enter → `new_game`); game-over: traced art, any key → title; playing: death → lives−1, respawn at phase start with cauldrons reset per reference observation (document), 0 lives → GameOver; `PhaseComplete(2)` (third phase) → `LevelComplete` → title with final score displayed (bonus-wave wiring is Plan 2).

- [ ] **Step 1: Write failing state-machine tests**

`step_game` Title + Enter → Playing; fire-edge spawns bullet; enemy overlap with ball → Death event, lives−1 exactly once (invulnerability window after respawn — duration from reference); death on same frame as `mix_ready` → phase does not complete (death wins, per reference — document if different); 3 deaths → GameOver; `PhaseComplete` advances phase, resets cauldrons, increments `repaint.shades_done`; third phase → LevelComplete → Title; **Review Focus 5**: death while `control_mode == Cat` returns control to Wiz on respawn, no double decrement.

- [ ] **Step 2: Run, verify fail** — `cargo test game`.

- [ ] **Step 3: Implement state machine (pure)** — all randomness seeded; rendering reads state only.

- [ ] **Step 4: Verify pass** — `cargo test` PASS, clippy clean.

- [ ] **Step 5: Implement scenes/HUD/repaint rendering** — wire `step_game` into the Task 1 accumulator loop; render per scene; repaint variants drawn instead of base terrain as shades complete.

- [ ] **Step 6: Visual verify — full playthrough** — play title → level 1 → all 3 phases → level complete → title; die 3× → game over → title. Capture frames at: title, phase 1/2/3 completion, game over. Compare each against reference (pixel-diff for title and game-over static screens; HUD layout side-by-side). Verify repaint progression matches reference order.

- [ ] **Step 7: Commit** (if approved) — `git add src/game.rs src/scenes src/hud.rs src/repaint.rs src/main.rs && git commit -m "feat: complete level-1 slice — scenes, HUD, repaint, phase chain"`

---

### Task 12: Slice verification and Windows deliverable

**Files:**
- Modify: `README.md` (create: how to run/build, controls, slice scope, what's deferred)

**Interfaces:**
- Consumes: the whole slice.
- Produces: verified `wizball.exe`, documented build/run instructions.

- [ ] **Step 1: Full check suite** — `cargo test` (all PASS, count reported), `cargo clippy --all-targets` (clean), `cargo build --release` (mac).

- [ ] **Step 2: Mac playthrough evidence** — fresh run: title → 3 phases → level complete; death path → game over. Screenshots saved to `reference/slice_final/`. Pixel-diff title vs `reference/title.png` = 0 differing pixels (palette reconciled in Task 2).

- [ ] **Step 3: Windows cross-build** — `cargo build --release --target x86_64-pc-windows-gnu`; verify `wizball.exe` exists, `file` reports PE32+ x86-64, size reported (soft budget ~10 MB). Assets embedded: exe runs standalone (no assets dir needed) — structural check that `assets.rs` uses `include_bytes!` only.

- [ ] **Step 4: README** — controls (P1 arrows+Space, Enter start, Esc quit), build commands for both targets, slice scope + deferred list, reference-process note. No claims beyond what was verified.

- [ ] **Step 5: Commit** (if approved) — `git add README.md && git commit -m "docs: slice README; verified Windows cross-build"`

- [ ] **Step 6: Handoff** — report test count, clippy status, exe size, playthrough evidence paths; user smoke-tests the exe on Windows (no Windows machine here — stated, not hidden).
