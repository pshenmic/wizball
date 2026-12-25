# Wizball — full-game completion (design)

Date: 2026-12-25
Status: approved (user: "I need a complete wizball game, the whole c64 original";
"don't ask me questions, just keep building")
Supersedes: nothing — extends `2026-11-16-wizball-remake-design.md` (the remake
design) from vertical slice to complete game.

## Intent

The vertical slice (tasks 1–12, branch `feat/vertical-slice`) proves the engine:
320×200 RT + integer letterbox present, 50 Hz pure sim, ball physics with spin/
drift, Catellite mode, paint drops, cauldron mixing, 3 color phases, repaint,
5 static enemies (2 kinds), SID-style audio, title/game-over scenes, Windows
cross-build. User played it and said: one level, buggy, no intro, no settings,
one enemy, level ends in an endless pit — "not even 1% of the game."

**Target: the whole C64 original**, per the 2026-11-16 spec's goals, plus the
two user-named additions (intro, settings). Pixel-exact fidelity contract stays:
all 8 terrains and every scene traced pixel-for-pixel from VICE captures; SID-
style audio transcribed from VICE SID-write logs.

## User answers (2026-12-25)

- **Scope**: the whole C64 original.
- **Bugs seen**: level end / endless pit (missing terrain data at trace tail —
  known), visual glitches (unspecified — found and fixed by the capture-diff
  audit in M7, plus hardening during each milestone).
- **Settings**: volume + display + key remapping (his addition; the original
  had none). In-memory per session (spec non-goal: save games).

## Scope inventory — what the original has vs what exists

| Feature | Original | Exists today |
|---|---|---|
| 8 levels × 3 color phases | yes | level 1 only |
| Terrain traced pixel-exact | 8 strips | 1 strip (1006 px, zero tail = the pit) |
| Enemy roster | many kinds, later levels shoot back | 2 kinds, 5 static spawns |
| Paint drops / cauldrons / mixing | yes | yes (level 1 targets are estimates) |
| Repaint per phase | yes | yes (3 shades) |
| Bonus wave after each phase | yes | missing |
| Lair + Wiz-Perk choice | yes | missing |
| Shop (pearls → power-ups) | yes | missing (pearls = score only) |
| Tubes between levels + unlock graph | yes (1–3 open, 4–8 unlock) | missing |
| Intro sequence | yes | missing (static title) |
| Ending after level 8 | yes | missing |
| Title / game over / high scores | yes | title + game over, no high-score table |
| Lives / score / extra life @100k | yes | lives + score; extra life missing |
| 1P (Wiz + fire-hold Cat) | yes | yes |
| 2P team (P2 drives Cat) | yes | missing (P2 KeyMap exists unused) |
| Settings menu | no (user addition) | missing |
| SID-style tunes | title, game, bonus, lair, ending, intro | title + game only |

## Decisions (builder's calls, stated for review)

1. **Settings contents**: music volume, SFX volume, display scale (fit / 2× /
   3× / 4× / 5×) + fullscreen toggle, key remapping for P1 and P2 (5 actions
   each). In-memory; applied live (`set_sound_volume`, window mode, input
   table). Settings reachable from Title; Esc/back returns.
2. **Input remap design**: `KeyMap` stays a plain struct; a runtime
   `InputConfig { p1: KeyMap, p2: KeyMap }` lives in `Settings`; `read_p1` /
   `read_p2` take `&InputConfig`. Settings scene: list actions, select one,
   press a key to bind (conflict = swap). Defaults are today's maps.
3. **2P team mode** is a late milestone (M6), not an early refactor: the
   original's team mode is P1 = Wiz, P2 = Catellite, so it is an input-routing
   change (`cat::step_cat` takes the P2 joystick when team mode), not a
   multi-ball refactor. 3/4P alternating stays stretch (spec).
4. **Scene enum** grows to: `Title, Intro, Settings, Playing, Bonus, Lair,
   Tube, Ending, GameOver`. Shop is an in-level HUD overlay, not a scene.
5. **Level flow**: phase complete → Bonus wave → Lair (perk choice) → next
   phase; after phase 3 → Tube scene (travel; lists unlocked levels, wiggle +
   fire) → next level's phase 0. After level 8 phase 3 → Ending. Level
   complete no longer returns to Title.
6. **Unlock graph**: levels 1–3 open at game start; completing level N
   unlocks N+1; persisted in `GameState` per session (no save games).
7. **Economy**: pearls are currency *and* score (100 pts as today); shop icons
   light at screen top while pearls > 0; wiggle left/right selects, fire buys;
   bought power-ups are active until death (Thrust, Beam/Double, Blazers,
   Sprays, Smart Bomb, Shields, Catellite summon); lair Wiz-Perks are
   permanent (survive death). Exact item table traced from reference in M2.
8. **Enemy roster** grows from the sprite checklist captured in M2; later
   levels add paint spheres that shoot back (enemy bullets reuse `Bullet`).
9. **Intro and Ending** recreated from VICE reference captures/recordings,
   traced like any other scene (no byte extraction).
10. **Audio**: VICE SID-write logs (cycle-stamped) are the note-exact source
    for every tune; WAV recordings for A/B. Tunes needed: title, game, bonus,
    lair, intro, ending, plus per-level variants if the original has them.
    SFX set grows with the new events (buy, perk, tube, extra life…).
11. **The pit** is fixed by data: full terrain traces have no zero tail;
    `ground_y` clamping stays, and the ball clamp uses the level width.
12. **Verification per milestone**: `cargo test` (pure logic), scripted input
    runs + `--screenshot` frame captures compared against reference captures,
    pixel-diff for static scenes; user playtest welcome, never blocking.

## Architecture deltas

- `input.rs`: `InputConfig` + `read_p1/read_p2(&InputConfig)`; KeyMap cloned
  from settings; P2 map used by team mode.
- `settings.rs` (new): volumes, display mode, key bindings; live application.
- `scenes/`: add `intro`, `settings`, `bonus`, `lair`, `tube`, `ending`.
- `game.rs`: `Scene` enum grows; `GameState` gains `level_idx`, `unlocked`,
  `pearls`, `shop` state, `upgrades` (per-run) + `perks` (permanent),
  bonus/lair/tube step functions; `GameEvent` grows (Buy, Perk, ExtraLife,
  TubeTravel…).
- `levels/`: `LevelData` × 8 (terrain PNG + heightmap + targets + enemy spawn
  table + cauldron positions + tube positions); `levels::get(idx)`.
- `entities.rs`: `EnemyKind` roster grows; enemy shoot-back; spawn tables.
- `paint.rs`: per-level `MixTarget` tables (traced, not estimated).
- `score.rs`: extra life @100k, high-score table (in-memory session).
- `audio.rs`/`audio/tunes.rs`: new tunes + SFX; volume channels.
- `video.rs`: display scale modes from settings (fit_scale parameterized).
- `tools/`: capture sweep scripts (drive VICE, stitch terrain strips, SID
  logs); extend `trace_terrain.py` to N strips.

## Reference sweep (M2) — VICE-driven

1. Boot `Wizball.d64` in `x64sc` (installed); use the crack's +11 trainer for
   level access to 4–8 and late scenes.
2. Capture every scene: title, intro, HUD, shop icons, cauldrons, bonus wave,
   lair, tube, ending, game over, high scores.
3. Drive the ball across each of the 8 levels; overlapping scroll frames
   stitched into full strips; trace with `trace_terrain.py`.
4. Capture every enemy/bubble type; extend the sprite checklist.
5. SID-write logs per tune + WAV recordings for A/B verification.
6. Measurements: bounce cadence, scroll speed, enemy speeds, pearl rates —
   refine the estimates currently marked "initial estimate" in code comments.

## Milestones

- **M1 — Shell**: settings scene (volumes, display, key remap), input
  remap plumbing, extra life @100k, high-score table on title/game-over.
  No new reference needed.
- **M2 — Reference sweep**: capture everything above; trace terrains 2–8 and
  all new scene/sprite assets; SID logs for all tunes. (Dominant cost; run
  early per spec risk note.)
- **M3 — Level flow**: level table ×8, tubes, unlock graph, level-complete →
  tube → next, intro scene, ending scene.
- **M4 — Economy**: pearls currency, shop overlay + power-ups, lair + Wiz-
  Perks, bonus waves.
- **M5 — Levels 2–8 content**: traced terrain + per-level enemy tables +
  per-level targets + per-level tunes wired in.
- **M6 — 2P team mode**: P2 drives Catellite; title mode select.
- **M7 — Fidelity pass**: pixel-diff audit of all static scenes vs reference,
  audio A/B, feel audit against measurements, glitch hunt (user's visual
  glitches land here).
- **M8 — Windows deliverable**: cross-build, package.sh, user smoke test.

## Risks

- Sweep reachability: late levels/ending need the +11 trainer or a playthrough;
  if a scene is unreachable, capture what is reachable and note the gap.
- Terrain stitching for 7 more levels: same pipeline as level 1, but strip
  width/scroll offsets must be measured per level.
- Enemy roster size unknown until the sweep; roster work is M5-bounded.
- macroquad audio: more concurrent sounds (music + SFX + bonus) may need
  channel/volume work.
- Scope creep from settings: keep it to the three sections above.