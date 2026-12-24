#!/usr/bin/env bash
# Package Wizball releases into dist/.
#
#   ./tools/package.sh            # macOS (native) + Windows (cross) build
#
# Output:
#   dist/wizball-macos/wizball            native arm64 binary + assets/
#   dist/wizball-windows/wizball.exe      Windows x64 binary + assets/
#   dist/wizball-windows.zip              ready-to-ship Windows archive
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

echo "==> Building macOS (native)"
cargo build --release
echo "==> Building Windows (x86_64-pc-windows-gnu)"
cargo build --release --target x86_64-pc-windows-gnu

DIST="$ROOT/dist"
rm -rf "$DIST"
mkdir -p "$DIST/wizball-macos" "$DIST/wizball-windows"

cp target/release/wizball "$DIST/wizball-macos/"
cp -R assets "$DIST/wizball-macos/assets"

cp target/x86_64-pc-windows-gnu/release/wizball.exe "$DIST/wizball-windows/"
cp -R assets "$DIST/wizball-windows/assets"

(cd "$DIST" && zip -qr wizball-windows.zip wizball-windows)

echo "==> Done"
ls -lh "$DIST"