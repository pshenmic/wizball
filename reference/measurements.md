# Wizball (C64, PAL) — reference measurements

Captured from `Wizball.d64` (the +11 "Jack Alien/Remember" crack, "WIZBALL +11
AND CHEATMODE 100%") running in VICE 3.10 (`x64sc`, homebrew arm64) on
macOS 26.5.1, driven entirely through VICE's remote monitor +
`tools/capture.py`. Method complies with ruling R11: screenshots, audio,
VIC position/scroll registers + cycle counters, and a differential RAM
search ($0000–$CFFF/$E000–$FFFF) for the ball's y position variable were
read — position/timing data only; no character/sprite bitmap data, code,
or music bytes were extracted. (The `dump` sound device's incidental
SID-write text log is discarded to `/dev/null` and never read.)

All pixel coordinates below are **visible-screen coordinates**: origin (0,0)
at the top-left of the 320×200 visible area. VICE BMP screenshots are
384×272 with the visible area at bmp offset (32, 36); `vis = bmp − (32, 36)`.

## Palette (RECONCILED — pixel-exact, unchanged this round)

`src/palette.rs` holds the Pepto PAL palette, verified pixel-exact against
VICE screenshots. VICE applies saturation/contrast even to external
palettes, so the session launches with `-VICIIextpal -VICIIpalette
tools/pepto-pal.vpl -VICIIsaturation 1000 -VICIIcontrast 1000`; rendered
pixels then equal the `.vpl` values exactly. `cargo test` passes (6/6,
re-run this round). The Task-1 provisional table was the older "Wikipedia"
C64 palette, not Pepto.

## Video standard — PAL (confirmed empirically)

VICE init log: `VIC-II: Initializing chip model "MOS8565" (63 cycles per
line, 312 raster lines)`. Frame = 63 × 312 = **19656 cycles**, 50.08 fps.
Cross-check: the monitor `registers` STOPWATCH counter advances ~971200
cycles/s wall ≈ 0.986× realtime, and consecutive frame triggers are
19656 ± 2 cycles apart (±2 = 6502 IRQ latency jitter; mean exactly 19656).

## Frame clock (how every timing number below was obtained)

The KERNAL jiffy clock is frozen (the crack disables the KERNAL IRQ), and a
`watch store $d012` traps 14×/frame (14 raster splits: lines 2,23,36,101,
108,148,161,174,176,193,209,225,239,241). The working clock:

* `frames <name> <n>` sets `watch store $d012` and keeps only traps whose
  newly stored value == 2 (the first raster split of each frame, raster
  line 2). Each kept frame is logged with the monitor `registers`
  **STOPWATCH** (absolute CPU cycle counter) + LIN/CYC, then a screenshot
  is taken while trapped. Verified: 25-frame stopwatch deltas = 491400 =
  25 × 19656 exactly.
* Periods are therefore stopwatch deltas ÷ 19656, exact to ±2 cycles
  (±0.0001 frame) per event.

## Boot / navigation keys (host keys, posted via CGEventPostToPid)

macOS 26 note: this GTK3 build's CVDisplayLink init fails, its Accessibility
tree is empty and it cannot be activated; System Events key injection lands
in whatever app IS frontmost. `capture.py key` therefore posts CoreGraphics
keyboard events (via ctypes, stdlib only) **directly to the x64sc pid**
(`CGEventPostToPid`), which works without focus (verified end-to-end with
the Cmd+W warp hotkey).
`-keymap 2` is REQUIRED: `-symkeymap` only sets `KeymapUserSymFile`, which
the default keymap index 0 ignores (verified: without it joykeys.vkm is
dead and the stock map stays active).

Sequence (host keys):
1. autostart → fake BASIC boot → crack scroll intro ("proudly presents").
2. **SPACE** → "DOCUMENTS TO WIZBALL" menu ("[SPACE] to read or [RUN/STOP]
   to start"). SPACE pages the docs (CONTROLS page quoted below).
3. **Tab** (= C64 RUN/STOP; host Escape is swallowed by GTK3, so joykeys.vkm
   maps Tab → row 7 col 7 with `!UNDEF Tab` first — the stock Tab=CBM entry
   otherwise shadows it, first-match wins) → crack picture screen.
4. **SPACE** → +11 trainer questions.
5. Trainer answers (below) → high-score title ("top scores" / "one player
   two player" alternating).
6. **F** (joystick fire) → player-select menu; **hold F ~5.5 s** → game
   starts (a short tap does not start). A further **F tap** after start drops
   the ball onto the landscape past the brief "get ready" phase.
7. **CONTROL PORT = PORT 1 (empirical, this round).** Although the docs say
   "JOYSTICK 1 (PORT DESIGNATED BY PRESSING FIRE)", the movement routine
   reads **port 1 ($DC01)**: holding right on port 1 drifts the ball / scrolls
   the terrain, while port 2 ($DC00) right does nothing. `capture.py boot()`
   now assigns **keyset B (host arrows + F) to port 1** via `-joydev1 3
   -joydev2 2` (VICE joydev 3 = Keyset 2 = keymap B; verified vs `x64sc -help`
   and joyport/joystick.c). So **arrows steer, F fires**, no runtime swap.
   (Keyset A = IJKL + G is left on port 2; it was not needed.)

In-game (docs CONTROLS page, verbatim): "Moving the joystick right puts
right hand spin on Wizball. Moving the joystick left puts left hand spin on
Wizball." "Pressing FIRE activates the weapons you are carrying." "[RUN/STOP]
- Pausemode on/off". So horizontal motion is spin-induced drift, not direct
position control. **Fire effect (verified):** with no weapon at spawn, FIRE
alone does nothing visible, but **FIRE + direction steers Catelite** (the cat
companion) in 1-player mode — holding F+right moved the cat ~80 px right while
the ball stayed centred. Working fire key = **F**.

## Trainer keys (+11, exact questions and answers used)

| # | Question (screen text) | Answer |
|---|------------------------|--------|
| 1 | Unlimited lives [Y/N] ?? | **Y** (keeps gameplay alive indefinitely) |
| 2 | Filth Raid comes nevermore [Y/N] ? | Y |
| 3 | Can't get black screen anymore [Y/N] ? | Y |
| 4 | Catelite can't die anymore [Y/N] ? | Y |
| 5 | Icon 1: Thrust or Anti-grav [T/A/CR] ? | RETURN (default) |
| 6 | Icon 2: Beam or Double [B/D/CR] ?? | RETURN (default) |
| 7 | Icon 3: Catelite [Y/N] ? | Y |
| 8 | Icon 4: Blazers [Y/N] ?? | Y |
| 9 | Icon 5: Wiz- or Cat spray [W/C/CR] ? | RETURN (default) |
| 10 | [C=] key to activate Smart bomb [Y/N] ?? | Y |
| 11 | [Q] key to activate Shields [Y/N] ?? | Y |

Also offered by the trainer (not used): "CHEATMODE: type WIZBOREWIZ while
the titlescreen is displayed to switch collision off!". Unlimited lives (Q1)
alone was sufficient: gameplay stayed alive for the entire measurement
session (no deaths, no return to menu — the prior round's "gameplay returns
to menu within seconds" was deaths with trainers off).

## Audio pipeline (silent, no macOS audio changes)

HARD requirement honored: no macOS audio setting is read or modified
anywhere in `capture.py` (no osascript volume/device commands; the old
`tools/audioroute.swift` was deleted).

VICE 3.10's `dump` sound device plays NOTHING — verified against the 3.10
release source (`src/arch/shared/sounddrv/sounddump.c`): its `write()` is a
no-op. Contrary to older VICE versions, its `-soundarg` file in 3.10
receives a TEXT log of SID register writes (`clks reg value` lines), **not
raw PCM** (observed directly; hence it is pointed at `/dev/null` and never
used). `sound_flush()` feeds the same sample buffer to the playback device
and to the recording device, so the boot-time `-soundrecdev wav
-soundrecarg .tmp/session_audio.wav` captures the real SID audio while
`dump` keeps playback silent. The recorder must be configured at boot
(runtime start resets the SID — prior-round finding, re-confirmed by the
source path `sound_state_changed → sound_close → sid_close`).

`rec <name> <seconds>`: start offset = current session-WAV size → wait N
wall seconds → end offset = new size → slice [start, end) → fresh WAV
header.

Format determination (empirical, per session):
* `fmt` chunk written by VICE: **48000 Hz, 1 channel, 16-bit**.
* Growth check: measured **95651–96093 B/s** vs expected 96000 B/s
  (err 0.10–0.36%) over 5–6 s windows at normal speed → rate/channels
  confirmed; wall time == emulated time (0.986× via STOPWATCH).
* `resget "SoundSampleRate"` = 48000; log: "Opened device `dump', speed
  48000Hz" / "reSID: MOS8580 ... sampling rate 48000Hz".

Non-silence evidence (stdlib `wave` + sample stats; both re-recorded through
the new dump+wav pipeline in the final single-process session):
* `title_tune.wav`: 2,881,536 frames = 60.03 s, mono 16-bit 48 kHz,
  **100.0% non-zero samples, peak 22047** (high-score title music).
* `game_tune.wav`: 2,881,536 frames = 60.03 s, mono 16-bit 48 kHz,
  **99.7% non-zero samples, peak 3950** (in-game music; quieter than title).
Both are reproducible: `rec` slices the live session recording by byte
offset, so re-running yields the same audio for the same screen state.

## The ball is a soft sprite (character-based), NOT a hardware sprite

During gameplay `$D015` = $37 (sprites 0,1,2,4,5 enabled) but all enabled
sprites sit static at Y≈248–252 (bottom border region; terrain decoration).
The ball is drawn with redefined characters (green #9AD284/#588D43 body with
a gray #6C6C6C/#444444/#959595 pattern) and moves smoothly. Its position is
not in any VIC register, and no RAM byte in $0000–$CFFF/$E000–$FFFF tracks
its pixel y linearly (exhaustive differential search over 4 bounce phases,
8- and 16-bit, scales ±1…±128 and ±40 stride) — so the ball was tracked
**pixel-wise**: green connected components (largest = ball; the smaller
green component is the Catelite companion), per cycle-stamped frame.

## Measurements

### 1. Bounce period = **128 frames** (2.556 s; 2,515,968 cycles)

Method: `frames bounce3 250 --hold fire` and `frames bounce2 200` (no input)
— the ball auto-bounces with or without fire. Ball bottom-y per frame from
green-component tracking; ground contacts = bottom-y maxima.
Raw evidence (bounce3):
* contact frames 25 → 153: Δstopwatch = **2,515,968 = 128 × 19656 exactly**
  → 128.000 frames.
* apex-to-apex (frames 89 → 217): Δstopwatch = 2,515,969 → 128.000 frames
  (±1 cycle).
* bounce2 (no fire): contacts 0 → 128: 128.0 frames; apexes 64 → 191:
  127.0 (±1 frame from plateau grouping of the flat apex).
The apex is a flat plateau (~13 frames at top-y 24, the ball "hangs"); the
bottom contact includes a squash (ball height 19 → 14 px, see size below).

Two bounce regimes observed (both real, state-dependent):
* **Full ground bounce (canonical): 128 frames**, bottom reverses at the
  rest floor y=163 with a squash (h 19→14). Seen in bounce2 + bounce3.
* Reduced elastic bounce: **122 frames**, bottom reverses at y=156 (7 px
  above the floor) with no squash (h constant 19). Seen in bounceF (250
  frames, contacts 90→212: Δsw/19656 = 122.0; apexes 29→151: 122.0).
The remake should use the 128-frame ground bounce as the primary cycle;
the 122-frame variant is noted for completeness.

**Re-verified this fix round during VERIFIED interactive gameplay** (port-1
input established, ball on the ground at spawn, no input): `fix2_bounce`
260 frames, ground contacts 94 → 222, Δstopwatch = **2,515,967 = 128×19656 − 1**
→ **128.000 frames** (±1 cycle). Ball cx constant 159.5, terrain shift 0
(confirms no drift without input). The 128-frame canonical period is
CONFIRMED; the 122-frame elastic variant was not re-encountered this round.

### 2. Apex height = **121 px** (±1 px)

Method: same sequences. Ball bottom-y: 163 at ground contact/rest → 42 at
apex. 163 − 42 = **121 px** of rise. (Top-y travels 150 → 24 = 126 px; the
5 px difference is the contact squash. Center-of-ball travel ≈ 123 px.)
Reported convention: rise of the ball's bottom edge above its resting
bottom edge. The reduced elastic bounce (bounceF) rises 114 px (156 → 42).

### 3. Horizontal drift at full spin = **2 px/frame (MEASURED, port 1)**

**The control port is PORT 1, not port 2.** The prior round's "zero drift"
was a wrong-port artifact: it drove port 2 ($DC00), which Wizball does not
read for movement. Holding right on **port 1** ($DC01 bit 3 clears
0xFF→0xF7) spins the ball and it drifts right. Verified end-to-end (see the
input-evidence section below).

Wizball keeps the ball at screen centre (cx≈159.5) and scrolls the world, so
the ball's *screen*-x delta is 0 while drifting; its *world*-x advance equals
the terrain scroll. The ball is a character-based soft sprite (no `$D00X`
hardware register tracks it), so drift was measured from the cycle-stamped
terrain scroll in the steady-state window:

Method: `fix2_long_right` (600-frame hold-right on port 1, stopped cleanly at
434). Spin builds for ~60-75 frames, then steady drift. Masked ground-band
column-profile cross-correlation (strip vis y148-166, ball x-range 135-185
excluded to avoid contamination; the ball paints/recolors terrain it touches,
so unmasked luminance correlation is unreliable):
* **f75 → f150: shift = +150 px over 75.00 frames = 2.000 px/frame,
  cross-correlation error 0 (exact pixel match).** ← full-spin steady state.
* f60 → f150: +168 px / 90.00 fr = 1.867 px/fr, err 0 (includes the tail of
  spin buildup: f60-75 ran at ~1.2 px/fr).
Frame counts are monitor STOPWATCH deltas ÷ 19656 (exact). The ball stayed
at cx 159.5 throughout f60-150 (camera following), confirming drift = scroll.
**Drift at full spin = 2 px/frame** (rightward world-x advance; spin-up takes
~75 frames of held direction before reaching this steady rate).

### 4. Scroll = **2 px/frame while moving (MEASURED); 0 at rest**

Same evidence as #3: while the ball drifts at full spin the terrain scrolls
at **2 px/frame** (f75→f150 = 150 px / 75 fr, err-0 masked cross-correlation).
At rest / no input the terrain is static (0 px/frame; `fix2_bounce` 260 fr,
cumulative shift 0). Note the scroll is a **software landscape redraw**, not
VIC fine-scroll: `$D016` stays **$C8** (bits 0-2 = 0) even while scrolling —
so `$D016` alone does NOT indicate Wizball's scroll; the terrain
cross-correlation is the authoritative measure. The underground strip
(vis y≥170) is static decoration and does not scroll; only the surface
ground band / landscape does.

### 5. Ball size = **20 × 19 px** rendered (in flight)

Method: tight green+gray bounding box of the ball component at apex frames
89/217 and mid-flight frame 110 of bounce3 (identical all three):
bmp x[182,201] y[60,78] → **20 wide × 19 tall**, ~272–276 colored pixels.
At ground contact/rest the ball squashes to **20 × 14 px** (n≈142, frames
25/153 and bounce2 rest frame). The ball occupies a 3×3 character cell
region (24×24 px allocation) but its rendered extent is 20×19. Hardware
sprite expansion registers `$D017`/`$D01D` = 0 (irrelevant — soft sprite).

### 6. Level-1 ground baseline = **y 163** (ball bottom at rest; floor y 164)

Method: resting ball (bounce2 frame 0, no input) green component:
vis x[150,169] **y[150,163]** — bottom edge 163, identical to the bounce
contact bottom. The physical bounce floor is therefore y = 164 (ball bottom
reverses at 163). Note the visible ground band's TOP edge is at **y 144**
(first solid gray row of the full-width ground texture, scanned at bmp
x=300); the ball rests drawn 19 px into that band (its full height), i.e.
the original renders the ball overlapping the ground mass at contact.
For the remake: terrain band top y=144; ball rest bottom y=163.

## Measurement session state / capture.py architecture

* Trainer: unlimited lives ON (Q1=Y) — gameplay never died/returned to menu
  (the prior round's "returns to menu within seconds" was deaths with
  trainers off).
* Joystick input verified at the CIA on the **control port 1 ($DC01)**:
  holding right/fire/left clears $DC01 bits 3/4/2 (0xFF→0xF7/0xEF/0xFB).
  Port 2 ($DC00) also responds to its keyset (bits 3/4/2: 0xDF→0xD7/0xCF/0xDB)
  but Wizball does not read port 2 for movement. See the input-evidence
  section below for the full chain.
* **Single persistent monitor connection** (`get_monitor()` / `_MON`): VICE
  3.10's remote monitor wedges if a client socket closes with output pending,
  and its tiny listen backlog fills with probe connections. The whole
  measurement session therefore runs in ONE process sharing one connection
  (`.tmp/session_driver.py`); `boot()` short-circuits when `_MON` is live and
  never probes while a shared connection exists. CLI-per-command still works
  for interactive use but the connect/close cycle can wedge — prefer the
  single-process driver for long sessions.
* `frames`/`wlog` delete their watchpoints before returning; a watchpoint
  trapping with no client wedges the monitor. Graceful stop:
  `touch .tmp/capture-stop` (breaks the loop at the next trap, cleans up).
  NEVER SIGINT a watchpoint loop.
* `frames` filters the 14×/frame `$D012` raster-split watchpoint to the
  line-2 trap (one per frame) and logs STOPWATCH/LIN/CYC + `$D011-$D016`.

## Input end-to-end evidence chain (this fix round)

The prior round concluded input "never reached the game" because held-right
produced no motion. Root cause: **it drove the wrong port (port 2).** The
chain that established input and fixed it:

1. **Keyset / device numbering verified** against `x64sc -help` and VICE 3.10
   source (`joyport/joystick.c`, `keyboard.c`, `keymap.c`): `-joydevN`
   0=none, 1=numpad, 2=Keyset 1, 3=Keyset 2. Keyset host keys come from the
   `.vkm` negative-row entries (`-1`=keymap A, `-2`=keymap B); the port a
   keyset drives is set by `-joydevN`, and `keyboard_key_pressed()` consumes a
   key as joystick BEFORE the keyboard queue when it matches an assigned
   keyset. `KeySetEnable`=1. Resources read back: KeySet2East=65363 (Right),
   KeySet2Fire=102 (f); KeySet1East=108 (l), etc.
2. **CIA proof (read-only `m $dc00 $dc01`):** with keyset B on port 2
   (old `-joydev1 2 -joydev2 3`), arrows cleared **$DC00** bits (right
   0xDF→0xD7, up 0xFE, down 0xFD, left 0xFB, fire 0xEF) while **$DC01 stayed
   0xFF**. So input reached the emulated joystick — but on port 2.
3. **Game-response test:** holding port-2 right for 250-600 frames with the
   ball on the ground gave **no drift / no scroll** ($D016=$C8, ball cx 159.5).
   Swapping keyset B onto **port 1** (`resset JoyDevice1 3 / JoyDevice2 2`)
   made arrows clear **$DC01 bit 3 (0xFF→0xF7)** and the ball **drifted right /
   terrain scrolled**. Port 1 is the control port.
4. **Fix baked into boot():** `-joydev1 3 -joydev2 2` (keyset B on port 1).
   Re-verified with NO runtime swap: 'right' clears $DC01 bit 3 (0xF7) and
   drifts the ball; 'fire'+right steers Catelite. Arrows steer, F fires.
5. Note on reading $DC01: it shares pins with the keyboard rows, so a raw read
   can show the row latch when DDRB ($DC03) is set to output; the definitive
   proof of port-1 input is the **game response** (ball drift / scroll), which
   is unambiguous.

## Concerns / caveats

* **Drift (#3) and scroll (#4) are now MEASURED (2 px/frame at full spin,
  port 1)** — the prior "ESTIMATED ≈0 / unmeasured" entries are superseded.
  The earlier null result was a wrong-port (port 2) artifact, not a game
  limitation.
* Drift is spin-induced: ~60-75 frames of held direction are needed to reach
  the full-spin steady rate (2 px/frame); before that the rate is lower. The
  ball stays screen-centred while drifting (camera follows), so drift is read
  from terrain scroll, not ball screen-x.
* Wizball scroll is a software landscape redraw — `$D016` stays $C8 even while
  scrolling; do not use `$D016` fine-scroll bits as the scroll indicator.
  Terrain cross-correlation must mask the ball's x-range (the ball recolors
  terrain it touches) and use the surface ground band (the underground y≥170
  is static).
* Bounce has two observed regimes (128-frame ground squash bounce vs
  122-frame reduced elastic bounce); 128/121 px is canonical and the 128-frame
  period was re-confirmed this round in verified gameplay.
* Apex height convention: bottom-edge rise (121 px). Top-edge rise is 126 px
  due to the 5 px contact squash; center rise ≈123 px.
* Ball is a character-based soft sprite (20×19 rendered), not a hardware
  sprite — no `$D00X` register tracks it; hardware sprites 0/1/2/4/5 are
  static bottom-border terrain.
* Fire alone at spawn has no visible effect (no weapon); FIRE+direction
  steers Catelite (verified). A bullet requires collecting a weapon icon.
* All numbers are from the level-1 start area, ball bouncing on the base
  floor (rest bottom y=163, ground band top y=144).

## Crack intro scroller + capture-pipeline gotchas (24 Dec, Task 3 round)

* **The crack intro is a long auto-scrolling scroller.** It advances on its
  own (~1 line per few seconds, hands-off verified over 60 s) AND on any key
  (space/fire/return all advance it). 400+ space presses did not end it in
  one sitting — sections repeat (greetings/bugs/credits cycle), so it is a
  long finite scroll, not a fixed-step menu. Nav marker for the real docs
  screen: **`[SPACE] to read`** (docs at row 0400); bare `DOCUMENTS`
  false-positives on the scroller credit at 0770.
* **$D012 raster differs by phase.** Gameplay: 4 traps/frame, lin cycling
  23→101→180→0. Crack intro: ~11 traps/s, **all lin=0** (different raster/IRQ
  setup). A lin=0-only trap stream means "still in the intro", not a dead
  raster.
* **`sidefx off`** after connecting: monitor reads of $D000–$DFFF clear CIA/
  VIC-II interrupt flags and can disturb the running game (Gemini-advised,
  adopted in `terrain_capture.py` right after boot).
* **VICE `screenshot` needs absolute paths.** Launched via `open`, VICE's cwd
  is `/`; a relative path silently produces a 0-byte file (the original
  `terrain_capture.py` FileNotFoundError). Fixed with `os.path.abspath()`.
* **Monitor-based keys beat CGEventPostToPid for scripted nav.**
  `c.key('down', k)` (VICE `keydown` command) needs no macOS TCC trust; the
  CGEventPostToPid path is responsible-process attributed (see memory
  nav-mystery-intro-phase). `terrain_capture.py` nav uses monitor keys only.
* **Monitor wedging:** a script that dies without `delete`-ing its watchpoint
  wedges VICE's remote monitor; recovery is `pkill -x x64sc` + fresh boot.
