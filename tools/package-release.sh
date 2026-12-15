#!/bin/sh
# Build the portable release packages (Linux + Windows) into dist/.
#
# Portability split (verified with ldd/readelf on the built binaries):
#   - Linux engine + terminal game: fully static musl (no libc at all).
#   - Linux GUI: glibc 2.28 baseline (Debian 10+ / Pardus), because winit
#     dlopens X11/Wayland/GL libraries at runtime, which does not work in a
#     fully static binary. Only glibc's own libraries are linked directly.
#   - Windows: pure-Rust gnu build via zigbuild.
#
# Prerequisites (build machine only; NOT needed on the target machine):
#   rustup targets x86_64-unknown-linux-musl and x86_64-pc-windows-gnu,
#   zig in PATH, cargo-zigbuild, python3 (for the zip), strip.
set -eu
cd "$(dirname "$0")/.."

VERSION="${VERSION:-0.3.0}"
LINUX_STAGE="dist/stage-linux/rodeo-${VERSION}-linux-x86_64"
WIN_STAGE="dist/stage-windows/rodeo-${VERSION}-windows-x86_64"

echo "== Linux engine + play (static musl)"
cargo build --release --target x86_64-unknown-linux-musl
cargo build --release --target x86_64-unknown-linux-musl --example play

echo "== Linux GUI (glibc 2.28 baseline)"
cargo zigbuild --release -p rodeo-gui --target x86_64-unknown-linux-gnu.2.28

echo "== Windows (zigbuild)"
cargo zigbuild --release --target x86_64-pc-windows-gnu
cargo zigbuild --release --target x86_64-pc-windows-gnu --example play
cargo zigbuild --release -p rodeo-gui --target x86_64-pc-windows-gnu

echo "== Staging"
rm -rf dist/stage-linux dist/stage-windows
mkdir -p "$LINUX_STAGE" "$WIN_STAGE"

cp target/x86_64-unknown-linux-musl/release/rodeo "$LINUX_STAGE/rodeo"
cp target/x86_64-unknown-linux-musl/release/examples/play "$LINUX_STAGE/play"
cp target/x86_64-unknown-linux-gnu/release/rodeo-gui "$LINUX_STAGE/rodeo-gui"
cp LICENSE "$LINUX_STAGE/LICENSE"
strip "$LINUX_STAGE/rodeo" "$LINUX_STAGE/play" "$LINUX_STAGE/rodeo-gui" 2>/dev/null || true

cp target/x86_64-pc-windows-gnu/release/rodeo.exe "$WIN_STAGE/rodeo.exe"
cp target/x86_64-pc-windows-gnu/release/examples/play.exe "$WIN_STAGE/play.exe"
cp target/x86_64-pc-windows-gnu/release/rodeo-gui.exe "$WIN_STAGE/rodeo-gui.exe"
cp LICENSE "$WIN_STAGE/LICENSE"

cat > "$LINUX_STAGE/README-LINUX.txt" <<'EOF'
RODEO 0.3.0 - Linux x86-64 build (portable)
============================================

Contents
--------
rodeo        - UCI chess engine (load this into a UCI GUI)
play         - terminal game against RODEO (no GUI needed)
rodeo-gui    - built-in native GUI, no third-party front end needed
LICENSE      - MIT license
README-LINUX.txt

No Rust toolchain, installer or root privileges are required.
Just extract and run.

System requirements
-------------------
- rodeo / play: none. They are fully static binaries (no libc needed),
  verified with `ldd` ("statically linked").
- rodeo-gui: a desktop session (X11 or Wayland) with an OpenGL driver
  (provided by the OS, e.g. Pardus/Debian), and glibc >= 2.28
  (Debian 10 or newer). The GUI binary itself only links glibc's own
  libraries; X11/Wayland/GL are loaded from the system at runtime.

Play with the built-in GUI
--------------------------
Run:

    ./rodeo-gui

A welcome screen lets you choose Story Mode (Rodeo talks, taunts and
acts) or Free Play (quiet board). Click a piece, then a highlighted
target square. Promotion auto-queens.

Play in a terminal
------------------
Run:

    ./play

You play White. Moves are UCI notation (e2e4, g1f3, e7e8q).
Type `moves` to list legal moves, `quit` to stop. Optional depth:
./play 8

Use RODEO in another GUI
------------------------
RODEO speaks UCI. Point Cute Chess, BanksiaGUI, En Croissant etc. at:

    /path/to/rodeo

Notes
-----
- UCI options: BumMode (default false), Personality (default true).
- The optional NASM feature is not enabled in this build.
- No opening book, no neural network, no endgame tablebases.

Nothing has just dropped.
EOF

cat > "$WIN_STAGE/README-WINDOWS.txt" <<'EOF'
RODEO 0.3.0 - Windows x86-64 build
==================================

Contents
--------
rodeo.exe      - UCI chess engine (load this into a UCI GUI)
play.exe       - terminal game against RODEO (no GUI needed)
rodeo-gui.exe  - built-in native GUI, no third-party front end needed
LICENSE        - MIT license

No installer or DLLs are required. It is unsigned, so Windows
SmartScreen may show a warning.

Play with the built-in GUI
--------------------------
Double-click rodeo-gui.exe. Choose Story Mode or Free Play on the
welcome screen, then click a piece and a highlighted target square.
Promotion auto-queens.

Play in a terminal
------------------
Open Command Prompt or PowerShell in this folder and run play.exe.
You play White; moves are UCI notation (e2e4, g1f3, e7e8q).
Type `moves` to list legal moves, `quit` to stop. Optional depth:
play.exe 8

Use RODEO in another GUI
------------------------
Add a UCI engine in Cute Chess, BanksiaGUI, En Croissant, etc. and
point it at rodeo.exe.

Notes
-----
- UCI options: BumMode (default false), Personality (default true).
- The optional NASM feature is not included (System V ABI only).
- No opening book, no neural network, no endgame tablebases.

Nothing has just dropped.
EOF

echo "== Archives"
tar -czf "dist/rodeo-${VERSION}-linux-x86_64.tar.gz" -C dist/stage-linux "rodeo-${VERSION}-linux-x86_64"
python3 - "$WIN_STAGE" "dist/rodeo-${VERSION}-windows-x86_64.zip" <<'PYEOF'
import os, sys, zipfile
stage, out = sys.argv[1], sys.argv[2]
root = os.path.basename(stage)
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
    for dirpath, _dirs, files in os.walk(stage):
        for name in files:
            full = os.path.join(dirpath, name)
            z.write(full, os.path.join(root, name))
PYEOF
(cd dist && sha256sum "rodeo-${VERSION}-linux-x86_64.tar.gz" "rodeo-${VERSION}-windows-x86_64.zip" > SHA256SUMS.txt)

rm -rf dist/stage-linux dist/stage-windows
echo "Done: dist/rodeo-${VERSION}-linux-x86_64.tar.gz"
echo "Done: dist/rodeo-${VERSION}-windows-x86_64.zip"
cat dist/SHA256SUMS.txt
