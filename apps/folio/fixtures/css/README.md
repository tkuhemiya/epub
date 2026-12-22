# The fixture book

Pages for the snapshot scenes and tests (DoD L2, Q6): one for each group of properties in `docs/CSS.md`, a kitchen sink, and a stylesheet that breaks its page. `src/fixture.rs` zips them into an EPUB in this order when a scene or test asks. Nothing here ships in the app.

On each page a line in monospace names the property, and what follows shows it. "SECRET" marks text that must never be drawn.

`fixture-font.ttf` is Atkinson Hyperlegible Next Italic with its name changed to "Folio Fixture" and its variation and layout tables dropped, so a test can tell it from the bundled faces. SIL Open Font License 1.1, in `crates/folio-ui/fonts/AtkinsonHyperlegibleNext-OFL.txt`.
