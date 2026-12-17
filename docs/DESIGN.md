# Desktop interface

The control window uses a chess scoresheet as its reference. The question it answers first is which move the engine recommends and what that means for White. Algebraic notation and signed evaluations share fixed columns. Grades remain written out and match the overlay colors.

The light palette uses paper #f7f6f2, ink #252622, secondary text #686961 and rules #dcdbd3. Geist is embedded for labels, with the existing monospace for moves and scores. Controls have a 4 px radius. There are no floating content cards, decorative status badges or colored primary buttons.

Analysis and Board settings have separate views. The action row stays below a scrollable body so both controls remain available at smaller window sizes. Capture and evaluation remain independently controlled.

The design follows the achromatic-ledger app direction from the installed design-taste-frontend skill, adapted to a compact native utility. The paper ground and algebraic notation provide the chess identity. Chromium inspection tools do not apply to this Rust/egui window. Review used native screenshots of empty, engine-populated and settings states. The 21st code checker skipped Rust files, so it supplied no automated design validation.

The craft review also follows *unslop* by [Damir Sokolovsky](https://heydamir.design/unslop), licensed under CC BY 4.0. Its guidance informed spacing, restrained color, type hierarchy and removal of unnecessary containers.

The analysis screenshot uses real Stockfish output for the included black_selection.png fixture in a temporary preview harness. It is a static visual review, with no active screen session. Preview code is excluded from the application.

![Analysis window](screenshots/analysis.png)
![Board settings](screenshots/settings.png)
