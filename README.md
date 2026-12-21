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

### Cloud agents

Cursor Cloud boots from [`.cursor/environment.json`](.cursor/environment.json). `baseInstall` runs `scripts/setup-cloud-env.sh`, which installs the Android SDK/NDK (pinned in that script), Kotlin `kotlinc`, OpenJDK 17, Rune CLI at the pinned git rev, and Rust android targets. Env vars land in `/etc/profile.d/folio-android-sdk.sh`.

To rebuild the machine image after changing the script or environment config: open the [environment on Cursor](https://cursor.com/dashboard/cloud-agents/environments/e/3d57c2aa-fcd6-11f1-88af-d6c969ff3bb3) and trigger a new build, or push to the default branch once the repo-managed config is merged (builds follow the saved `environment.json`).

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
