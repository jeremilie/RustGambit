# Contributing to RustGambit

Bug reports, fixes and new board themes are welcome. Issues labeled [good first issue](https://github.com/jeremilie/RustGambit/labels/good%20first%20issue) are a good place to start.

## Set up

Follow [Build from source](README.md#build-from-source) to install Rust, Stockfish and the platform build tools. Then check that everything passes before you change anything:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

`cargo test --locked --release -- --include-ignored` also runs the Stockfish integration test. You can try recognition without capturing the screen by passing a screenshot: `cargo run --release --locked -- tests/fixtures/start.png`.

[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) explains which file handles capture, vision, tracking, the engine and the overlays.

## Pull requests

- Keep each pull request to one change, and say how you tested it.
- Add or update a test in `src/tests.rs` when you change recognition, tracking or grading. A screenshot that fails to recognize makes a good fixture in `tests/fixtures/`.
- Run the three commands above. CI runs them on macOS and Windows.
- Changes to capture or the overlays need a manual check on a real desktop. List the platform you checked.

## Reporting recognition problems

Use the bug report template. Attach a screenshot of the board, cropped to the board if you prefer, and the log file it names. Recognition problems are much easier to fix with the image that caused them.

By contributing you agree that your work is licensed under the [GPL v3 or later](LICENSE), like the rest of the project.
