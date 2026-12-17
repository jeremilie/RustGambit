# RustGambit third-party notices

The application is distributed under the GNU GPL v3 or later. See [LICENSE](LICENSE). Upstream components retain their own licenses.

| Component | Source and terms |
| --- | --- |
| Stockfish (external UCI engine, optional in the app bundle) | [Stockfish 19](https://github.com/official-stockfish/Stockfish/releases/tag/sf_19), GPL v3. The evaluation model in the classifier follows [Stockfish 16.1](https://github.com/official-stockfish/Stockfish/blob/sf_16.1/src/uci.cpp). |
| shakmaty | [niklasf/shakmaty](https://github.com/niklasf/shakmaty), GPL v3 or later |
| egui and eframe | [emilk/egui](https://github.com/emilk/egui), MIT or Apache 2.0. See the upstream font notices. |
| image | [image-rs/image](https://github.com/image-rs/image), MIT or Apache 2.0 |
| windows-sys | [microsoft/windows-rs](https://github.com/microsoft/windows-rs), MIT or Apache 2.0 |
| cc | [rust-lang/cc-rs](https://github.com/rust-lang/cc-rs), MIT or Apache 2.0 |
| Reference artwork and fixtures | Piece silhouettes and synthetic boards derived from [python-chess 1.11.2](https://github.com/niklasf/python-chess/tree/v1.11.2), GPL v3 or later, with chess piece artwork by Colin M. L. Burnett. |

The original icon artwork, labeled screenshot, and chesscom_shapes.npz are preserved from the original repository. The standard templates and synthetic fixtures were generated once using the original renderer with NumPy 2.2.6, OpenCV 4.12.0.88 and Qt/PySide6 6.10.3. These tools are not shipped or used at runtime.

Cargo.lock records dependency versions. Before redistributing binaries collect all applicable copyright and license notices, including transitive crates and fonts, and provide corresponding source for the distributed GPL components. If bundling an engine, include the matching engine notices and make its exact corresponding source available. The macOS packaging script copies the selected engine's AUTHORS, Copying.txt and README.md.

Geist, embedded in the desktop interface, is copyright 2024 The Geist Project Authors and licensed under the SIL Open Font License 1.1. The license is preserved in assets/fonts/OFL.txt and copied into macOS and Windows bundles.
