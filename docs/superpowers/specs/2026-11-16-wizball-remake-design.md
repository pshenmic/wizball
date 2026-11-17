# Wizball — from-scratch Windows remake (design)

Date: 2026-11-16
Status: approved (2026-11-16)

## Intent

Remake **Wizball** (Sensible Software, 1987, C64 — Jon Hare & Chris Yates, music by
Martin Galway) from scratch as a native Windows game. The user supplied the original
disk image (`Wizball.d64`, a crunched crack release `WIZBALL+11&C/REM`, single PRG at
`$0801`) as a behavior reference. This is a fan remake for personal use: all code,
art, and sound are newly authored; nothing is ported, emulated, or ripped from the
original binary.

**Fidelity chosen by the user: faithful C64-style.** Original mechanics recreated
1:1, 320×200 resolution in the C64 16-color palette, SID-style chiptune sound,
50 Hz PAL game feel.

**Stack chosen by the user: Rust + macroquad.** Native, small (~5 MB),
dependency-free Windows exe, cross-compiled from the development Mac.

## Goals

- Complete game: 8 levels × 3 color phases, paint-drop collection and cauldron
  mixing, inter-level travel via tubes, power-up shop (pearls), bonus waves,
  lair scene with Wiz-Perk choice, lives/score/extra-life, title and game-over.
- 1-player mode (Wiz + fire-hold Catellite control) and 2-player team mode
  (second player drives Catellite).
- Faithful look and feel: C64 palette, **pixel-exact art everywhere (user
  decision)** — sprites, HUD, font, and all 8 scrolling terrains traced
  pixel-for-pixel from emulator reference captures; integer upscaling, fixed
  50 Hz simulation, SID-style audio recreations of the original themes.
- The original's ending sequence after level 8, recreated from reference
  (builder's call: "complete game" includes it).
- Deliverable: `wizball.exe` for Windows x64, built from macOS, assets embedded
  (single file, runs offline, no installer required). Size is a soft budget,
  ~10 MB expected (builder's call: mono 22.05 kHz PCM music with tight loops;
  "~5 MB" in the approach sketch was aspirational, not a cap).
- macOS dev build runs identically for development and verification.

## Non-goals

- Emulation, 6502 porting, or extracting code/graphics/music bytes from the d64.
- Modernized graphics, rearranged levels, rebalanced difficulty, QoL changes.
- Web/mobile ports, online features, installers, code signing.
- Save games (original had none; high score kept in memory per session).

## Anti-goals (failure even if it "works")

- Placeholder/mock art, sound, or mechanics anywhere in the shipped game.
- Game feel that diverges from the original (bounce cadence, spin steering,
  scroll speed) without reference evidence.
- A Windows artifact that was never proven to build, or a mac build that was
  never actually played.

## Constraints

- Dev machine: Apple Silicon macOS, Rust 1.92.0 + rustup installed (targets:
  aarch64-apple-darwin, wasm32-unknown-unknown). Homebrew available.
- Windows target: `x86_64-pc-windows-gnu` rustup target **installed**;
  `brew install mingw-w64` **user-approved, in progress**; `.cargo/config.toml`
  linker config still to write.
- macroquad **0.4.16** (verified current on crates.io, 2026-07-30). Audio API:
  `load_sound_from_bytes` (WAV via quad-snd), `play_sound`/`play_sound_once`,
  `PlaySoundParams { looped, volume }`, `set_sound_volume`, `stop_sound`. No
  streaming synthesis — all audio is pre-rendered PCM.
- macroquad has no built-in gamepad support; keyboard is the primary input.
- No Windows machine available for testing: the exe is verified by successful
  cross-build; runtime smoke test on Windows is the user's. The mac build is
  played and screenshot-verified during development.
- The d64 is packed; studying the original requires running it in **VICE**
  (`brew install vice` — user-approved, in progress).

## Original mechanics (researched; to be verified against VICE reference)

Sources: Wikipedia, C64-Wiki, original Ocean manual (c64.com), lemon64 doc.

- Story: Zark drained Wizworld of color; Wiz and cat Nifta become Wizball and
  Catellite to repaint 8 levels, each in 3 shades (darkest → lightest).
- Levels start monochrome (3 grey shades). Each level needs 3 colors mixed from
  primaries **red, blue, green**. Shooting colored bubbles/enemies releases
  paint droplets that fall to the ground.
- **Only Catellite collects droplets.** In 1P, hold fire + joystick to drive the
  cat (Wiz is then uncontrollable and vulnerable). Collected paint fills the
  cauldrons at screen bottom; correct quantities produce the target color in
  the rightmost cauldron and repaint the landscape.
- Levels mostly supply one primary each; travel between levels via
  tubes/craters. Levels 1–3 open initially; 4–8 unlock progressively.
- Wiz **always bounces** at a fixed rate; left/right spins the ball and only
  causes horizontal drift — until control upgrades are bought.
- Green **pearls** dropped by certain aliens are currency; collecting them
  lights shop icons at screen top; wiggle left/right to select, fire to buy.
  Power-ups: Thrust/Antigrav (control), Beam/Double (bidirectional fire),
  Catellite summon, Blazers (super laser), Wiz/Cat Spray (mutually exclusive),
  Smart Bomb, Shields.
- After each color phase: **bonus wave** (shoot Wiz lookalikes for points/extra
  lives; can end early by deliberate suicide without losing a life). Then the
  **lair**: Nifta drinks milk, Wiz mixes; guardian angel offers a **Wiz-Perk** —
  one permanent upgrade (survives death) or 1000 × level points.
- Scoring: aliens 10–500, pearls 100, droplets 150, color completed 2000,
  level completed 7500; extra Wizball every 100,000.
- Later levels: paint spheres shoot back.
- Original modes: 1P, 2P alternating, 2P team, 3/4P variants.

## Approaches considered

1. **TypeScript + Canvas + Electron** — fastest iteration, user's daily
   language, in-browser verification; ~200 MB bundle. Rejected by user.
2. **Rust + macroquad** — native ~5 MB exe, cross-compiles from macOS via
   mingw-w64; slower iteration, sample-based audio. **Chosen by user.**
3. **C# + MonoGame** — official `dotnet publish -r win-x64` cross-path; farther
   from user's stack, ~70 MB bundle. Rejected by user.
4. Dropped before presentation: Godot (editor-driven engine, against
   from-scratch spirit), C++/SDL2 (mingw fiddliness, no upside over Rust).

## Architecture (builder's calls, stated for review)

- Cargo project at workspace root: `Cargo.toml`, `src/`, `assets/`,
  `.cargo/config.toml`. Edition 2021. Deps: `macroquad = "0.4.16"` only
  (gamepad via `gilrs` is a stretch add-on, not core).
- **Loop**: fixed 50 Hz accumulator simulation; render every frame; all game
  logic in pure-ish state structs, rendering reads state. Deterministic given
  input sequence (seeded RNG for any randomness).
- **Rendering**: 320×200 render target, nearest-neighbor integer upscale to
  window (letterboxed), C64 palette constants. Sprite art as PNG sheets in
  `assets/`, embedded via `include_bytes!` for the single-exe deliverable.
  C64-style bitmap font recreated as pixel data.
- **State machine**: Title → Playing → BonusWave → Lair (Wiz-Perk) → Playing /
  GameOver; level map with tube transitions and unlock graph.
- **Modules**: `physics` (bounce/spin/gravity), `entities` (Wiz, Cat, enemies,
  bullets, droplets, pearls), `level` (terrain, scroll, tubes, color phases),
  `paint` (cauldron quantities, mix table), `shop` (icons, pearls, perks),
  `audio`, `input`, `scenes`.
- **Audio**: SID-style synth module (3 voices: pulse/saw/triangle/noise, ADSR,
  simple filter) renders **mono 22.05 kHz** PCM → in-memory WAV →
  `load_sound_from_bytes`. Music themes transcribed from VICE audio recordings
  of the original (Martin Galway's title/in-game/bonus tunes), rendered to
  tight loopable buffers. SFX synthesized the same way. All real synthesis, no
  samples from the original.
- **Input**: keyboard (arrows = joystick, Space/Ctrl = fire, Enter = start,
  P = pause, Esc/Q = quit-to-title; 2P: WASD + Tab or similar — finalized
  against usability). Key mapping shown on title screen.
- **Data**: per-level terrain/enemy/color-requirement tables hand-authored
  from VICE reference captures; the color-mix table from C64-Wiki/manual as
  starting point, verified in-game.

## Fidelity reference process (pixel-exact, user decision)

1. VICE (approved) loads `Wizball.d64`. Build a **reference library** under
   `reference/` (workspace, not shipped):
   - Frame captures of every scene: title, all 8 levels' terrains at
     successive scroll offsets (drive the ball across each level; terrain
     scrolls, so overlapping frames cover the full landscape pixel data),
     every enemy/bubble type, HUD/shop icons, cauldrons, bonus wave, lair,
     ending, game over.
   - Audio: cycle-stamped SID-write logs (VICE dump device) as the
     note-exact transcription source (user-approved 2026-11-17, audio
     equivalent of pixel tracing), plus WAV recordings for A/B verification.
   - Measurements: bounce cadence, scroll speed, sprite sizes, colors.
2. Trace captures into pixel-exact PNG assets (sprites, font, terrain strips
   stitched from scroll frames). This is tracing reference output, not
   extracting bytes from the binary.
3. Side-by-side pixel comparison of remake vs reference during the fidelity
   milestone; diff must be empty for static scenes.

## Milestones

1. **Skeleton**: cross-compiler config, Cargo project, window, 320×200
   target, 50 Hz loop, input, Wizball bounce/spin physics in a test arena.
2. **Reference library**: VICE capture pipeline, all scenes/terrains/audio
   captured, pixel-exact asset tracing pipeline proven on level 1.
3. **Core loop**: scrolling terrain, shooting, enemies, droplets, Catellite
   collection, cauldrons, one full color phase end-to-end with real assets.
4. **Full game**: 8 levels + tubes + unlock graph, shop/pearls/perks, bonus
   waves, lair, ending, lives/score/extra lives, title/game-over, 2P team mode.
5. **Fidelity pass**: pixel-diff audit of all scenes, audio matched to
   recordings, feel audit against reference measurements.
6. **Windows deliverable**: cross-build `x86_64-pc-windows-gnu`, embedded
   assets, user smoke test on Windows.

## Verification

- `cargo test` — unit tests for paint mixing, scoring, unlock graph, physics
  step, shop affordability (pure logic, no mocks).
- `cargo build --release` (mac) — builder self-verifies each milestone with
  scripted input runs + frame capture, compared against the reference library
  (builder's call; user playtests at milestones are welcome but not blocking).
- Pixel-diff of static scenes against reference captures (fidelity milestone).
- `cargo build --release --target x86_64-pc-windows-gnu` — exe produced;
  runtime check on Windows is the user's (no Windows machine here).
- `cargo clippy` clean.

## Risks

- **Pixel-exact terrain is the dominant cost** (user chose maximum fidelity):
  8 levels traced from scroll-frame captures. The capture pipeline must be
  proven early (milestone 2) before committing to the full trace effort.
- Some original scenes may be hard to reach in VICE (late levels, ending) —
  the crack's +11 trainers may provide level access; otherwise play through.
- Music transcription from recordings is approximate; SID quirks (filter
  resonance, ring mod) simplified — "SID-style", not cycle-exact.
- macroquad audio looping/latency quirks may need buffer-size workarounds.

## Left to the builder

- Exact constants (gravity, bounce impulse, scroll speed, enemy patterns)
  extracted from reference at implementation time.
- Internal module boundaries beyond the sketch above, asset file layout,
  keyboard mapping details, RNG seeding strategy.
- Stretch items (only after goals are met): gilrs gamepad support, 3/4P
  alternating modes, Wiztips title mini-manual.
