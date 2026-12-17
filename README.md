# RustGambit

RustGambit reads a visible 2D chessboard and draws up to three ranked Stockfish moves over it. The arrow window lets clicks pass through. A separate draggable evaluation bar shows the score from White’s perspective. Capture, recognition and analysis run locally. Use engine assistance only for practice and analysis where the rules permit it.

## Windows download

[Download RustGambit for Windows x64](https://github.com/jeremilie/RustGambit/releases/download/windows-v2.0.0/RustGambit-2.0.0-Windows-x64.zip) · [Installation, verification and troubleshooting](docs/WINDOWS.md)

Extract the ZIP and open **rustgambit.exe**. Keep the bundled Stockfish 19 executable beside it.

## Build from source

Use macOS 14 or later with Xcode Command Line Tools, or Windows 10 version 2004 or later with the MSVC C++ build tools and Windows SDK. Install [stable Rust](https://rustup.rs/) with rustfmt and Clippy. Development was tested with Rust 1.98. Install [Stockfish](https://stockfishchess.org/download/) for your processor.

On macOS with Homebrew, run the following in Terminal. Run `xcode-select --install` first if the command line tools are missing.

```sh
brew install stockfish
git clone https://github.com/jeremilie/RustGambit.git
cd RustGambit
cargo run --release --locked
```

On Windows, clone the same repository and run these commands in PowerShell from the checkout, using the actual path to your engine.

```powershell
$env:STOCKFISH_PATH = 'C:\Chess\stockfish.exe'
cargo run --release --locked
```

Set `STOCKFISH_PATH` to an executable to override discovery. On macOS use `export STOCKFISH_PATH="/absolute/path/to/stockfish"`. RustGambit also checks beside the executable, the app bundle, a local `engine/` folder, standard Homebrew locations and PATH.

## Use the desktop app

1. Show a flat, unobstructed chessboard on one display. Select **Start analysis**. On macOS, allow Screen & System Audio Recording for the app or terminal host, then quit and reopen it. The renamed app may need fresh permission.
2. The first ranking updates when the engine finishes. Match the colored arrows to the candidate list. For promotions the board and list name the piece. The vertical promotion chooser restricts analysis to available promotion moves.
3. Toggle **Eval bar** independently. Drag it into position. Positive scores favor White, negative scores favor Black, M indicates mate, and a dash means no current evaluation. The bar follows board orientation. Switch both arrows and evaluation off to stop capture.
4. Open **Board settings** to set the bottom color, side to move or full FEN, then choose **Apply position**. FEN controls turn and special rights. **Select area…** lets you drag between opposite corners. Escape or right-click cancels. **Use auto-detect** resumes tracking a moving board.

Start from the initial layout or after White’s first move to learn a new theme. Midgame recognition uses piece templates, printed ranks, highlights and checks. Estimates are marked. A screenshot alone cannot establish castling history, all en passant opportunities or move counters. If detection fails, reveal the board, use manual selection or supply a matching FEN. Clear an old FEN before changing games. Animated pieces, textured or 3D boards, occlusion and protected surfaces can prevent recognition.

### Move grades

Dark green marks Best. Bright green marks Excellent or Good, within 30 centipawns and 3.5 percentage points, or 85 centipawns and 9 points, respectively. Dark blue marks Great when the leader has at least 45% expected score and leads by 18 points. Light blue marks Brilliant for sound accepted sacrifices that lose at least two points of material through the continuation. Other second and third moves are gray and orange. Grades are local heuristics. The evaluation split uses a nonlinear scale.

## Build and verify

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked --release -- --include-ignored
cargo build --locked --release
target/release/rustgambit tests/fixtures/black_selection.png
```

The ignored integration test and the last command require Stockfish. The PNG command analyzes one image without capturing the screen. It prints the detected area, FEN, orientation and ranked lines on macOS. The Windows GUI executable is `target/release/rustgambit.exe`.

### Package for macOS

Run `scripts/package-macos.sh` on the target architecture. It builds and verifies an ad hoc signed `dist/RustGambit.app` and a versioned ZIP. By default the app uses a separately installed engine. To include Stockfish, point `STOCKFISH_PATH` at a standalone executable and `STOCKFISH_NOTICES` at the corresponding directory containing AUTHORS, Copying.txt and README.md. The notices default to the engine’s directory. These local builds are not notarized.

GitHub Actions checks macOS and Windows, runs Stockfish integration on both platforms and tests the extracted Windows package. The macOS CI bundle requires a separately installed engine. See [development and verification](docs/DEVELOPMENT.md) and [third-party notices](THIRD_PARTY_NOTICES.md). Licensed under [GPL v3 or later](LICENSE).
