# Agent rules

The law for anyone changing this repo, human or agent. `VISION.md` says why; this file says what. If a check and a paragraph disagree, the check wins: fix the paragraph.

## Commands

| Command | What it does |
|---|---|
| `cargo xtask ci` | fmt check, clippy with warnings as errors, all tests, `scripts/test-kotlin.sh`, then the fence. **Must pass before every commit** (the pre-commit hook runs it). |
| `cargo xtask fence` | Crate boundaries, 600-line file limit, debt ledger, agent hook policy, lint canary. |
| `cargo xtask debt` | Regenerates `debt.md` after adding or removing an `#[expect]`. |
| `cargo run -p folio` | Desktop dev window at S24 FE size. |
| `cargo run -p folio -- --snap out.png --scene dark` | Headless render to PNG. Scenes: `light`, `dark`, `sepia`, `oled`, `opened` (with no scene, the theme follows the system). |
| `rune dev` | Hot-patching dev loop (edits in `crates/folio-ui` patch live). |
| `cargo run -p folio-cli -- inspect book.epub` | What the EPUB reader sees in a book. |
| `cargo run -p folio-cli -- dump book.epub 3` | The document model of spine item 3. |
| `scripts/fetch-corpus.sh` | Downloads the test corpus (`scripts/corpus.txt`) into `corpus/`. |
| `cargo run --release -p folio-cli -- corpus corpus` | Parses every chapter of every corpus book (DoD L1). |
| `cargo run --release -p folio-cli -- paginate corpus` | Paginates the corpus with Rune's text engine and checks the page invariants (N1, N3). |
| `cargo run -p folio -- book.epub` | Desktop window reading a book (added to the library). Scenes `reading-light`, `reading-dark`, `reading-sepia`, `reading-oled`, `reading-page2`, `reading-menu`, `reading-images`, `reading-cover` need the corpus. |
| `rune android run -p folio --abi arm64-v8a` | Build, install and launch on the phone. |
| `rune android build -p folio --abi x86_64,arm64-v8a` | Signed debug universal APK (Folio Kotlin in `apps/folio/android/kotlin`). |
| `bash scripts/setup-cloud-env.sh` | One-shot Android/toolchain setup (Ubuntu; idempotent). Cloud agents run this via `baseInstall`. |
| `bash scripts/setup-kotlin-test-deps.sh` | Downloads pinned JUnit into `target/kotlin-test-deps/` (network; **not** run from `cargo xtask ci`). |
| `bash scripts/test-kotlin.sh` | JVM tests for `apps/folio/android/kotlin/.../logic` (invoked by `cargo xtask ci`). |
| `bash scripts/android-emulator-verify.sh` | google_apis emulator L7/A1/A5 e2e; artifacts under `target/android-e2e/`. |

**Kotlin on macOS:** `brew install kotlin`, then `bash scripts/setup-kotlin-test-deps.sh`. If `kotlinc` or JUnit jars are missing, `scripts/test-kotlin.sh` exits with one line pointing at setup (CI never downloads).

First clone: `git config core.hooksPath .githooks`.

## Crates

| Crate | Path | Job | May depend on |
|---|---|---|---|
| `folio-core` | `crates/folio-core` | Domain: typography defaults, palettes and contrast, locators, reading-log maths. Pure, std only. | nothing |
| `folio-epub` | `crates/folio-epub` | Reads EPUB containers: OPF metadata, manifest, spine, resource bytes. | `roxmltree`, `zip` |
| `folio-doc` | `crates/folio-doc` | Chapter XHTML + CSS to the document model: blocks, styled runs, images, anchors, footnotes. The CSS subset is in `docs/CSS.md`. | `roxmltree` |
| `folio-layout` | `crates/folio-layout` | Paginates a chapter. Pure: line measuring comes in through the `Measure` trait. | `folio-core`, `folio-doc` |
| `folio-library` | `crates/folio-library` | The book store: SHA-256 identity, private copies, parsed books, saved positions. | `folio-doc`, `folio-epub` |
| `folio-ui` | `crates/folio-ui` | Rune views and the Rune line measurer. Draws state; never reads files or calls the platform (book bytes come in through `Resources`, saves go out through `Shelf`). | `folio-core`, `folio-doc`, `folio-layout`, `rune` |
| `folio` | `apps/folio` | The app: Android `cdylib` + desktop dev binary. Thin wiring. `AndroidManifest.xml` lives here. | anything |
| `folio-cli` | `apps/folio-cli` | CLI over the same crates, for agents and debugging. | anything |
| `xtask` | `xtask` | The fence. | anything |

`xtask/src/boundaries.rs` enforces the "may depend on" column. A new crate fails the fence until it has a rule there.

## Rules

- **Lints.** `[workspace.lints]` in `Cargo.toml` is the fence's first layer. No `unwrap`, `expect`, `panic!`, `todo!`, `dbg!` or `println!` outside tests; no `unsafe`. Clippy pedantic is on and warnings fail.
- **Exceptions.** Use `#[expect(lint, reason = "...")]`, never `#[allow]` (clippy refuses it). Then run `cargo xtask debt` so the exception shows in `debt.md`. Prefer fixing the code.
- **Never weaken the fence to get green.** Don't loosen a lint, delete a check, skip the hook (`--no-verify`, `-n`, `core.hooksPath`), or mark a failing test ignored. A Claude Code hook (`scripts/vcs-command-policy.sh`) blocks the bypasses; `cargo xtask fence` tests that hook. Loosening a rule needs the owner's sign-off.
- **Files** stay under 600 lines. Split by job.
- **Tests earn their place.** Test behaviour the DoD names (cite the ID, e.g. `// DoD L9`), not implementation details. UI tests use Rune's headless `Runtime`.
- **DoD first.** A feature is done when its `docs/DOD.md` check passes. Reference the requirement ID in the commit message.
- **Local only.** Never add the INTERNET permission or a network crate. `apps/folio/src/manifest_tests.rs` enforces the permission.
- **Pins.** Dependencies are exact (`=x.y.z`). Rune moves only with `rune pins sync`, followed by `cargo xtask ci`. The toolchain in `rust-toolchain.toml` matches Rune's.

## Reference code

Read the source before guessing an API. In `~/code/OSS/`:

- `rune`: the framework. `ANDROID.md`, `crates/rune/README.md`, `examples/`. Rune's headless tooling (`--snap`, `--list-scenes`, element-tree dumps) is how you check UI work.
- `anomaly-rune-ui`: component patterns on Rune (desktop-oriented).
- `readium-css`, `readium-kotlin-toolkit`: the EPUB settings model, user-over-publisher cascade, locators, parsing.
- `crengine`: KOReader's own EPUB/CSS renderer, the closest precedent for ours (hyphenation, CSS subset).

## Stop and ask

- Changing a DoD requirement, or anything in "Decided" in `docs/DOD.md`.
- Adding a dependency to a library crate.
- Anything that would need network access.
