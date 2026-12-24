# Wizball

A faithful native remake of **Wizball** (Sensible Software, 1987, Commodore 64),
written in Rust with [macroquad](https://macroquad.rs). No emulator — the game
runs natively on macOS and Windows at the C64's 320×200 PAL resolution, 50 Hz,
with the original Pepto palette.

## Playing

### macOS

```sh
cargo run --release
```

Or build a distributable:

```sh
./tools/package.sh      # → dist/wizball-macos/ and dist/wizball-windows.zip
```

Run `dist/wizball-macos/wizball` from that directory (it reads `assets/` from
the working directory).

### Windows

Unzip `wizball-windows.zip` and double-click `wizball.exe`. The `assets/`
folder must sit next to the executable. No runtime dependencies beyond
Windows 10 x64.

## Controls

| Action        | Key                          |
|---------------|------------------------------|
| Ball left/right | ← / → (or A / D)            |
| Cat walk      | ← / → while in Catellite mode |
| Wiz / Catellite toggle | Fire on ground / in air |
| Fire          | **Space** (or Left Ctrl)      |

- **Wiz** mode: steer the ball left/right; it bounces and drifts with spin.
- **Catellite** mode: walk the cat across the terrain, collect paint drops,
  and reach the cauldron to repaint the world.
- Shoot planets and rockets for paint droplets and pearls.

## Building from source

Requirements:

- Rust (stable, edition 2021)
- macOS or Linux host (Windows build is cross-compiled)

### Windows cross-build (from macOS/Linux)

```sh
rustup target add x86_64-pc-windows-gnu
brew install mingw-w64        # macOS; or apt install gcc-mingw-w64-x86-64
cargo build --release --target x86_64-pc-windows-gnu
```

The linker is configured in `.cargo/config.toml`:

```toml
[target.x86_64-pc-windows-gnu]
linker = "x86_64-w64-mingw32-gcc"
```

## Development

```sh
cargo test             # 139 unit tests
cargo run --release    # play
cargo run -- --screenshot out.png   # headless-ish screenshot hook
```

### Layout

| Path            | What                                          |
|-----------------|-----------------------------------------------|
| `src/game.rs`   | Pure 50 Hz state machine (`step_game`)        |
| `src/physics.rs`| Ball physics (gravity, bounce, spin, drift)   |
| `src/entities.rs`| Bullets, enemies, droplets, pearls           |
| `src/cat.rs`    | Catellite walking + paint collection          |
| `src/scroll.rs` | Smooth camera scroll                          |
| `src/repaint.rs`| Terrain recolor on phase completion           |
| `src/levels/`   | Level-1 terrain data (embedded PNG)           |
| `src/audio.rs`  | SID-tune PCM synthesis + SFX                  |
| `src/scenes/`   | Title / playing / game-over rendering         |
| `assets/`       | Sprite atlas, font, terrain strip             |
| `tools/`        | Capture + measurement scripts (VICE)          |

Audio is generated in code (SID register traces → PCM), so the only runtime
files are the three PNGs in `assets/`.