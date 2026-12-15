# RODEO

**Relevant One Damn Eye Open Opponent** — a small bitboard chess engine written in
Rust, with an optional NASM x86-64 helper.

- Version: `0.3.0`
- Protocol: UCI
- Target: Linux x86-64 (developed on Arch Linux)
- Long-term aspirations (not claims): 314, 2718, 3141 Elo

> Nothing has just dropped.

## Status

RODEO v0.3.0 is a GUI overhaul over the v0.2.0 engine: Rodeoo the star-headed
character (welcome screen, Story/Free Play modes, dialogue + backteller,
check-flame effects, checkmate sword cinematic), portable static Linux
engine builds, and a glibc-2.28-baseline GUI for older Debian-family systems
(Pardus school computers included). The v0.2.0 engine strength work remains
unchanged:

RODEO v0.2.0 is a strength-focused pass over the v0.1.0 baseline:

- Complete legal move generation: castling, en passant, promotion, checks,
  checkmate, stalemate, 50-move rule, repetition and basic insufficient material.
- Bitboard board representation with incremental make/unmake and Zobrist hashing.
- Handcrafted evaluation: material, tapered piece-square tables, mobility, pawn
  structure, passed pawns, bishop pair, rook files, rook on the seventh, king
  safety and pawn shelter.
- Search: iterative deepening with aspiration windows, alpha-beta/PVS,
  quiescence with delta pruning, null-move pruning, late move reductions, check
  extensions, transposition table with mate-score adjustment, killer moves and
  history heuristic.
- Pseudo-legal move generation inside the search, with a single legality check
  after make, for better nodes per second.
- Time management for `depth`, `movetime`, `wtime`/`btime` with increments, and
  `stop`.
- Transposition table retained across moves within a game and cleared on
  `ucinewgame`.
- UCI front end with asynchronous search.
- `BumMode` for intentionally poor (but always legal) play.
- Personality lines on **stderr** only.
- Native desktop GUI in `gui/`, built with egui/eframe. The engine crate itself
  remains dependency-free; GUI dependencies are isolated to the `rodeo-gui`
  workspace member.

No opening book, no neural network, no endgame tablebases, no 3141 Elo claim.

## Build

```sh
cargo build --release
./target/release/rodeo
```

Pure Rust, no runtime dependencies.

Optional NASM path (not enabled by default, see `asm/README.md`):

```sh
cargo build --release --features asm
```

The `asm` feature requires `nasm` and `ar` in `PATH`.

## Prebuilt releases

Standalone Linux and Windows binaries are attached to the GitHub release:

<https://github.com/JamesAnanenkovic/R.O.D.E.O.O/releases>

| Platform | Archive | Contents |
| --- | --- | --- |
| Linux x86-64 | `rodeo-0.3.0-linux-x86_64.tar.gz` | `rodeo`, `play`, `rodeo-gui` |
| Windows x86-64 | `rodeo-0.3.0-windows-x86_64.zip` | `rodeo.exe`, `play.exe`, `rodeo-gui.exe` |

No Rust toolchain is needed to run these, and no root privileges or package
installation are required — extract and run.

**Portability (Linux).** The engine and terminal game are fully static
(x86-64 musl, verified with `ldd`: no shared libraries at all). The GUI needs
a glibc 2.28 baseline (Debian 10+ / Pardus) plus the desktop's own
X11/Wayland and OpenGL driver libraries, which it loads at runtime; it links
only glibc's own libraries directly, and its fonts are embedded. A fully
static GUI is not viable because winit dlopens the display/GL libraries,
which musl static binaries cannot do — this was verified empirically, not
assumed. Checksums are published as `SHA256SUMS.txt`. Rebuild the packages
with `tools/package-release.sh`.

## Windows build

A ready-to-run pure-Rust Windows x86-64 package is available at:

```text
dist/rodeo-0.3.0-windows-x86_64.zip
```

It contains `rodeo.exe` (UCI engine), `play.exe` (terminal game),
`rodeo-gui.exe` (built-in native GUI), the license, and Windows-specific
instructions. The binaries were tested under Wine.

To rebuild the Windows executable without a Windows machine, install the GNU
target and cross-compile with Zig:

```sh
rustup target add x86_64-pc-windows-gnu
cargo install cargo-zigbuild
cargo zigbuild --release --target x86_64-pc-windows-gnu
cargo zigbuild --release -p rodeo-gui --target x86_64-pc-windows-gnu
```

The Windows build uses the pure-Rust fallback. The optional NASM helper is not
included because it targets the System V ABI, not Windows x64.

## Play

Terminal game (you play White):

```sh
cargo run --release --example play
```

The optional number is the search depth (default 6):

```sh
cargo run --release --example play -- 8
```

Moves use UCI notation (`e2e4`, `g1f3`, `e7e8q`). Type `moves` to list legal
moves and `quit` to stop.

To play on a graphical board, load the release binary into any UCI GUI (Cute
Chess, En Croissant, BanksiaGUI, etc.):

```sh
cargo build --release
# engine command:
/home/nizam/rodeo/target/release/rodeo
```

## Desktop GUI

RODEO also ships with its own small native GUI, so you can play without a third-
party chess front end:

```sh
cargo run --release -p rodeo-gui
```

The GUI lives in `gui/` and is a separate workspace member. It depends on
`eframe`/`egui`; the engine crate stays zero-dependency.

What it does:

- Click-to-move board with legal-move dots, capture rings, last-move highlight,
  check highlight, and board coordinates.
- Play as White or Black; the board flips automatically.
- Engine depth slider (1–12), New Game, Stop while searching, and live
  eval/nodes/time readout.
- Search runs on a background thread. The transposition table is reused between
  moves and cleared on a new game.
- Promotion is automatic (queen).
- RODEO's personality lines appear in the side panel.

A desktop session (X11 or Wayland) is required. The board uses Unicode chess
glyphs when a suitable system font is found (FreeSerif, DejaVu Sans, Segoe UI
Symbol, Arial Unicode). If none is available it falls back to lettered discs.

Run the GUI tests with:

```sh
cargo test -p rodeo-gui
```

## UCI usage

RODEO speaks standard UCI. Example session:

```
uci
isready
ucinewgame
position startpos moves e2e4 e7e5
go depth 6
stop
quit
```

Supported commands:

`uci`, `isready`, `ucinewgame`, `position startpos|fen ... [moves ...]`,
`go depth|movetime|wtime|btime|winc|binc|movestogo|infinite`, `stop`, `quit`,
`setoption`, `d` (prints the board to stderr).

UCI options:

| Name | Type | Default | Meaning |
| --- | --- | --- | --- |
| `BumMode` | check | `false` | Occasionally pick a random legal move |
| `Personality` | check | `true` | Emit one-liners on stderr |

All protocol output goes to stdout. Diagnostics and personality go to stderr, so
stdout is never contaminated.

## Architecture

```
rodeo/                      # workspace root
├── build.rs                # optional NASM linkage
├── asm/
│   ├── README.md
│   └── popcnt.asm
├── benches/
│   └── perft.rs
├── gui/                    # native egui GUI (separate crate)
│   ├── Cargo.toml
│   └── src/main.rs
├── src/
│   ├── main.rs
│   ├── lib.rs
│   ├── bitops.rs           # Rust popcount + optional NASM wrapper
│   ├── board/
│   │   ├── mod.rs          # types, squares, moves
│   │   ├── position.rs     # bitboards, make/unmake, attacks, draw state
│   │   ├── movegen.rs      # pseudo-legal + legal generation, perft
│   │   ├── attacks.rs      # leaper tables, sliding attacks
│   │   ├── zobrist.rs      # deterministic keys
│   │   └── fen.rs          # FEN parse/serialise
│   ├── engine/
│   │   ├── search.rs       # iterative deepening, negamax, quiescence
│   │   ├── evaluation.rs   # handcrafted evaluation
│   │   ├── ordering.rs     # TT / MVV-LVA / killers / history
│   │   ├── transposition.rs
│   │   └── time.rs         # UCI clock and budget allocation
│   ├── uci/
│   │   ├── mod.rs          # protocol loop and threaded search
│   │   └── commands.rs     # `go` / move parsing
│   └── personality/
│       ├── mod.rs
│       └── messages.rs
└── tests/
    ├── movegen.rs
    ├── perft.rs
    ├── search.rs
    └── uci.rs
```

## Testing

```sh
cargo test                              # fast engine suite
cargo test -p rodeo-gui                 # GUI logic and engine-thread tests
cargo test --release --test perft -- --ignored  # deep perft reference
cargo bench                             # perft + search micro-benchmarks
```

Verified reference perft results (release build):

| Position | Depth | Nodes | Result |
| --- | --- | --- | --- |
| Startpos | 5 | 4,865,609 | pass |
| Kiwipete | 4 | 4,085,603 | pass |
| Position 3 | 5 | 674,624 | pass |
| Position 4 | 4 | 422,333 | pass |
| Position 5 | 4 | 2,103,487 | pass |
| Position 6 | 4 | 3,894,594 | pass |

Additional movegen tests cover castling through check, en passant pins,
promotion choices, illegal UCI move rejection, and make/unmake hash restoration.

Search tests cover mate-in-one, checkmate, stalemate, BumMode legality, and an
80-ply self-play run. Evaluation tests check symmetry and material sensitivity.
UCI tests spawn the real binary and check the handshake, bestmove output,
illegal position lines, sequential searches in one game, and `stop`.

## Assembly policy

Rust is the default implementation. A NASM `popcount` helper lives in
`asm/popcnt.asm` behind the opt-in `asm` feature, with the pure-Rust
`u64::count_ones` fallback always available. It is **not** adopted as the default
without benchmark evidence. See `asm/README.md`.

## Personality

RODEO is harsh, brief, cold and occasionally absurd. Signature line:

> Nothing has just dropped.

The voice is isolated in `src/personality/` and writes only to stderr. It can be
disabled with `setoption name Personality value false`.

## Bum Mode

`setoption name BumMode value true` makes RODEO occasionally choose a random
legal move after searching. Legality is never compromised.

## Rating estimate (provisional)

### v0.2.0 strength pass

A direct 40-game match between v0.1.0 and v0.2.0 at 2s + 0.02s (20 openings,
colors reversed) finished **31 wins, 4 draws, 5 losses** for v0.2.0. That is
approximately **+270 Elo** for the new build, with a wide 95% interval of about
+123 to +415 Elo. The absolute rating has not been re-measured yet; treat the
v0.1.0 anchor below as a starting point, not a v0.2.0 claim.

### v0.1.0 baseline

Measured with a gauntlet against Stockfish 19 using `UCI_LimitStrength` and
`UCI_Elo`, time control 5s + 0.05s, 12 short opening lines, 268 games total.

| Stockfish UCI_Elo | Games | RODEO score | Score |
| ---: | ---: | ---: | ---: |
| 1320 | 4 | 4.0 | 100.0% |
| 1500 | 12 | 12.0 | 100.0% |
| 1800 | 20 | 14.5 | 72.5% |
| 1900 | 20 | 14.0 | 70.0% |
| 1950 | 20 | 12.0 | 60.0% |
| 2000 | 60 | 41.0 | 68.3% |
| 2050 | 60 | 30.5 | 50.8% |
| 2100 | 60 | 28.5 | 47.5% |
| 2400 | 12 | 3.0 | 25.0% |

Logistic fit over these results gives a provisional **~2080 Elo**, with an
approximate 95% interval of **2030-2130** under these conditions.

This is not a CCRL rating. Stockfish's `UCI_Elo` scale is itself approximate,
the sample is dominated by fast games, and the opening set is small. Treat the
number as a rough anchor, not a published rating.

Reproduce a single level with:

```sh
cutechess-cli \
  -engine name=RODEO cmd=./target/release/rodeo proto=uci \
  -engine name=SF2100 cmd=/path/to/stockfish proto=uci \
    option.UCI_LimitStrength=true option.UCI_Elo=2100 \
  -each tc=5+0.05 -rounds 60 \
  -openings file=tools/openings.pgn format=pgn \
  -concurrency 6 -maxmoves 200 -recover
```

## Tournament use

RODEO is a normal UCI engine and can be driven by Cute Chess or any UCI GUI.
PGN recording is the tournament tool's responsibility. The provisional estimate
above is not a substitute for an official tournament rating.

## Results log

| Version | Opponent | Games | W | D | L | Notes |
| --- | --- | --- | --- | --- | --- | --- |
| 0.3.0 | — | — | — | — | — | GUI/story overhaul + portable release; engine unchanged from 0.2.0 |
| 0.2.0 | RODEO 0.1.0 | 40 | 31 | 4 | 5 | approx +270 Elo, tc 2s+0.02s |
| 0.1.0 | Stockfish 19 UCI_Elo ladder | 268 | 152 | 15 | 101 | provisional ~2080, tc 5s+0.05s |

## License

MIT. See `LICENSE`.
