# Development and verification

See the [README](../README.md) for installation, configuration, commands and packaging. Keep Cargo.lock under version control. The production target is a native desktop app on macOS 14+ with Windows support from source.

## Migration inventory

| Behavior | Implementation and checks |
| --- | --- |
| Screen capture, exclusion and permission handling | capture.rs wraps ScreenCaptureKit on macOS and GDI on Windows. The Objective-C file in native bridges asynchronous Apple blocks and AppKit fullscreen window policy. A worker copies each bitmap while valid. Manual verification requires a graphical desktop. |
| Board detection and image processing | vision.rs detects grid intersections and fits a checker pattern, resamples 64 cells, segments connected components, filters move dots and reads printed ranks. Geometry tests include board movement, theme changes and resizing. |
| Tracking and overrides | tracker.rs matches masks, learns artwork, tests legal continuations through two plies, recovers prior states and accepts explicit FEN, turn and orientation. Tests exercise the original selected-piece screenshot, rotation, missed moves, check glow, estimated turns, castling, en passant and underpromotion. |
| Engine and grading | engine.rs runs Stockfish locally via UCI with two threads, 48 MiB hash, up to three lines and 380 ms search time. It emits a complete preview at depth 10 or later and retains the last complete ranking. Integration tests check legality, distinct moves, cancellation and promotion filtering. |
| Desktop controls and overlays | The control window uses eframe. overlay.rs shares geometry between Windows eframe viewports and macOS nonactivating AppKit panels via mac_overlay.rs. session.rs coordinates capture, screen coordinates, board relocation and evaluation. Dropping a search cancels its process and disconnects results. Tests cover stale results, evaluation scaling and monitor geometry. |
| Packaging | Cargo builds the executable. The macOS script creates a bundle with a statically linked capture bridge and optionally a separate Stockfish binary. The Windows script bundles the verified Stockfish 19 x64 executable and source. See [Windows testing](WINDOWS.md). The repository does not contain engine binaries. |

## Assets

The annotated tag `chessvision-original-1.0.10` preserves the original source, tests, notices and launchers. The original shape archive and icons are retained under assets. The embedded pieces.bin contains 104 separate 190-byte records, each with an ASCII piece, two little-endian f32 tone metrics and 181 bytes of MSB-first 38×38 mask bits. Eight 13×9 rank masks follow. It combines six original rendered variants per piece with 32 samples from the archive. The synthetic PNGs in tests/fixtures were rendered from the original test harness. The black_selection fixture is unchanged.

## Desktop release checks

- On a fresh installation, deny capture and confirm the app stays stopped. Grant access, relaunch and start analysis. Confirm clicks reach the board through arrows and that overlays do not appear in captured frames.
- On macOS enable Stage Manager, turn on both overlays, then enter native fullscreen in another app showing `tests/fixtures/black_selection.png`. Confirm the arrows appear over the board and the evaluation shows White above Black. Drag the bar without switching Spaces. Switch to `tests/fixtures/start.png` in the same fullscreen window. Check that the arrows realign, the score updates, Black appears above White, and the bar stays where you dragged it. Exit fullscreen, then turn off both overlays and confirm neither panel lingers.
- Try a browser board and a fullscreen board. Move the board, rotate it, resize it and move it between displays. Test selection in both drag directions, cancellation and returning to auto-detection.
- Test an in-progress position, a matching FEN, incorrect FEN, promotion chooser and a finished game. Compare candidate notation and grades with the overlays.
- Drag the evaluation bar and toggle arrows separately. Stop both during a search. The next session should not show an old evaluation.
- Check engine and capture warnings in `~/Library/Logs/RustGambit/rustgambit.log` or `%LOCALAPPDATA%\RustGambit\rustgambit.log`. No screen images are logged.
- For a bundled build, unset STOCKFISH_PATH and run the PNG check through `dist/RustGambit.app/Contents/MacOS/rustgambit`. Check the signature with `codesign --verify --deep --strict dist/RustGambit.app`.
