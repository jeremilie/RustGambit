# Changelog

## 2.0.0 (2026-12-17)

- Rewrote ChessVision in Rust as RustGambit, with an eframe panel, ScreenCaptureKit capture on macOS and GDI capture on Windows.
- Board tracking follows legal moves two plies ahead, recovers earlier positions and accepts a FEN, turn and orientation override.
- Up to three graded Stockfish moves drawn as click-through arrows, plus a separate draggable evaluation bar.
- Promotion chooser support limits analysis to the promotion moves on offer.
- The arrows and evaluation bar stay visible over fullscreen Spaces and Stage Manager on macOS.
- Portable Windows x64 release with Stockfish 19 bundled.

## 1.0.10 (2026-12-03)

- Last Python release, published as ChessVision. Its source is kept at the tag `chessvision-original-1.0.10`.
