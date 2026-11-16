# Wizball (VICE 3.10) reference measurements

Emulator: `/opt/homebrew/bin/x64sc` (VICE 3.10, GTK3, PAL MOS8565 — 63 cycles/line,
312 lines, ~50 Hz). Disk: `Wizball.d64` (packed crack "WIZBALL +11 AND CHEATMODE
100%", +11 trainers). Driven via `tools/capture.py` over the VICE text remote
monitor (TCP 127.0.0.1:6510). All reference art/audio is captured from the running
emulator (screenshots + SID audio); nothing is extracted from the disk image.

## Palette (RECONCILED — pixel-exact)

`src/palette.rs` now holds the Pepto PAL palette, verified pixel-exact against VICE
screenshots. VICE applies saturation/contrast even to external palettes, so the
session launches with `-VICIIextpal -VICIIpalette tools/pepto-pal.vpl
-VICIIsaturation 1000 -VICIIcontrast 1000`; rendered pixels then equal the `.vpl`
values exactly. `cargo test` passes (`palette::tests::c64_matches_pepto_pal_table`).
The Task-1 provisional table was the older "Wikipedia" C64 palette, not Pepto.

## Silent playback + WAV recording (solved, with caveats)

VICE 3.10 on this machine cannot both play silently and record WAVs via the obvious
shortcuts (all verified):
- `-sounddev null` — no such device (runtime list: coreaudio/dummy/dump); an unknown
  name makes `sound_open()` fail entirely.
- `-sounddev dummy` — `bufferspace()` never yields space, so `sound_flush()` never
  calls `recdev->write()`: 0-byte WAVs.
- `-soundvolume 0` — `sound_run_sound()` `memset`s the sample buffer to 0 when
  `amp==0` (sound.c), so recordings are silent too.
- coreaudio -> BlackHole virtual device — plays silently but records pure silence
  (PEAK=0 even while the crack intro music plays); BlackHole provides no running
  audio clock for the cycle-based SID.

Working solution used by `capture.py`: coreaudio -> a real, software-mutable output
device with the macOS system output muted. The user's default device (PreSonus
Studio 1824c) exposes NO software volume/mute, so `boot()` switches the default
output to "MacBook Pro Speakers" (`tools/audioroute.swift`) and mutes; `quit`
restores both. The mute is applied after VICE's sample buffer, so recordings are
unaffected. Side effect: other apps' audio is redirected+muted for the session.

Recording must be configured AT BOOT (`-soundrecdev wav -soundrecarg ...`): starting
the recorder at runtime via `resset "SoundRecordDeviceName"` sets
`sound_state_changed`, and `sound_flush()` then calls `sound_close()` -> `sid_close()`,
destroying the running SID state (music stops, recording goes silent). `rec()`
therefore slices the last N seconds out of the continuous boot-time session recording.

## Boot / crack navigation (keys)

The crack needs several keypresses to reach gameplay. Host keys are injected with
macOS System Events (`capture.py key`); the keymap (`tools/joykeys.vkm`) splits input:
- host SPACE -> C64 keyboard space (crack intro / docs / wiztips).
- host `f` -> joystick keyset-2 FIRE only (player menu / gameplay). Keyboard `f` is
  undefined so fire cannot open "wiztips". Arrows -> keyset-2 directions.
- The key-injection must set VICE frontmost and wait ~0.4 s for focus to settle before
  sending the key, or the key lands in the previously-frontmost app.

Sequence (observed):
1. Autostart loads the crack intro (fake "**** commodore 64 basic v2 ****" boot screen).
2. SPACE -> "DOCUMENTS TO WIZBALL" docs screen ("[SPACE] to read or [RUN/STOP] to start").
3. RUN/STOP (host Escape) -> bitmap picture, then FIRE -> the +11 trainer questions.
4. Answer trainers (Y/N -> `n`; icon/[T/A/CR] prompts -> RETURN). ~12-36 prompts.
5. -> high-score title ("top scores", "one plr / two plrs"). FIRE -> player-select menu.
6. Player menu: HOLD FIRE ~5 s ("one plr - hold down fire") to start one player.
   A short tap does not start; the game briefly shows the level then returns to the menu.

`reference/title.png` = the high-score title screen. `reference/title_tune.wav` and
`reference/game_tune.wav` = 60 s each, verified non-silent (100% non-zero samples,
peaks 19067 / 12815). `reference/level1_start.png` = level-1 landscape + HUD.

## Physics measurements — BLOCKED (specifics)

The six requested quantities (bounce period frames, apex height px, drift px/frame at
full spin, scroll px/frame, ball sprite size, level-1 ground baseline) could NOT be
reliably measured. Extensive effort was made; the blockers are:

1. Frame-accurate capture trigger. The KERNAL jiffy clock ($A0-$A2) is FROZEN during
   gameplay (Wizball disables the KERNAL IRQ), so the jiffy watchpoint never fires.
   A store watchpoint on the raster register $D012 fires 14 times per frame (the game
   programs 14 raster IRQ splits: raster lines 2,23,36,101,108,148,161,174,176,193,
   209,225,239,241 then repeats), not once per frame. Capturing "every 14th trap" or
   "at raster==2" gives per-frame shots but is slow (~0.5 s/trap monitor overhead) and
   the raster phase drifts. A conditional watchpoint (`watch store $d012 if $d012==$02`)
   did not parse (VICE printed an empty condition).

2. Remote-monitor watchpoint wedge. If a watchpoint traps while no client is connected,
   VICE's remote monitor never detects the closed socket and refuses new connections
   (wedged). Watchpoints MUST be deleted before closing. Also `Monitor.resume()` must
   not drain the socket before `wait_trap()` (the drain consumes the trap banner) —
   fixed in capture.py (`resume(drain=False)`).

3. Gameplay instability. After starting, the game shows the level for only a few
   seconds then returns to the player-select menu, so sustained controlled-input
   sequences (hold right / bounce in place) could not be captured reliably.

4. Ball not identifiable. In the captured gameplay frames the ball could not be
   isolated as a distinct sprite: white-pixel blobs are 8 px-wide HUD/text characters,
   and frame-diffs are spread across the whole play area (landscape + multiple sprites),
   so the ball's bounding box / apex / ground contact could not be tracked.

Partial observations (not the requested precise values):
- Scroll: cross-correlation of landscape strips between consecutive per-frame shots
  gave 0 px/frame at level-1 start (the ball has not reached the scroll edge; the
  landscape is static there). The actual scroll speed could not be measured because
  the ball could not be driven to the scroll edge reliably.
- Per-frame gameplay shots were captured (`reference/pr_*.bmp`, 38 frames at a fixed
  raster line with right held) and are available for a follow-up attempt.

Suggested follow-up: use a VICE savestate at a stable gameplay moment (not used here
to avoid extracting memory), or drive the joystick via a method that keeps the game
in a playable state, and identify the ball sprite via its hardware-sprite coordinates.