# Folio

A personal Android EPUB reader built for long, comfortable reading sessions. Written in Rust on [Rune](https://github.com/anomalyco/rune).

- Why: [`VISION.md`](VISION.md)
- What "done" means: [`docs/DOD.md`](docs/DOD.md), backed by [`docs/research/`](docs/research/)
- Rules for changing it: [`AGENTS.md`](AGENTS.md)
- Lint exceptions: [`debt.md`](debt.md)

## Setup

```sh
git config core.hooksPath .githooks     # the fence runs before each commit
cargo install --git https://github.com/anomalyco/rune --rev 53027b66d2b168f86a5920c42edc1fa17fbe0cc4 rune-cli
cargo xtask ci                          # everything green?
```

The toolchain installs itself from `rust-toolchain.toml`.

For Android you also need the Android SDK (platform + build-tools), the NDK, a JDK and `kotlinc`. See `~/code/OSS/rune/ANDROID.md`, "Prerequisites".

## Run

```sh
cargo run -p folio                                   # desktop window, phone-sized
cargo run -p folio -- --snap home.png --scene dark   # headless PNG
rune dev                                             # hot-patching loop
rune android run -p folio --abi arm64-v8a            # on the phone, over USB
cargo run -p folio-cli -- inspect path/to/book.epub
```

## Layout

```
apps/folio        Android entry + desktop host, AndroidManifest.xml
apps/folio-cli    CLI over the same crates
crates/folio-core domain: typography, palettes, locators, reading-log maths (std only)
crates/folio-epub EPUB container reading
crates/folio-ui   Rune views
xtask             the fence
docs/             DoD and research
```

## Adding or removing a crate

Each library crate does one job and can be pulled out cleanly:

1. Add or remove it in `crates/` and its line in `[workspace.dependencies]`.
2. Add or remove its rule in `xtask/src/boundaries.rs`.
3. Run `cargo xtask ci`.
