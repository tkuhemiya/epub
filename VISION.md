# Vision

Folio is the best EPUB reader I can build for myself: an Android app for long reading sessions that's easy on the eyes, keeps me absorbed, and shows me how much I read.

It's a personal app. It runs on one phone (Galaxy S24 FE), reads English EPUB files, and never touches the network.

## What it optimises for

1. **Long sessions.** Defaults come from the research in `docs/research/`: text size, line length, spacing, contrast, light and dark themes, brightness below the system minimum.
2. **Getting in fast.** Tap an EPUB in My Files and it opens to the page. No import step.
3. **Staying in.** Immersive pages, notifications silenced on request, nothing that animates or pings unless I caused it.
4. **Knowing my habits.** A GitHub-style chart of daily reading, and a local log that lets me test settings (Bionic on or off, fonts, themes) on my own reading.

What "done" means is in [`docs/DOD.md`](docs/DOD.md). Every requirement there has an ID and a check.

## How it's built

- **Rune for everything**, including the book renderer. We write our own EPUB layout on Rune's text engine and borrow ideas from Readium and KOReader's crengine (`~/code/OSS/`). The risk is real: EPUB is HTML and CSS, and we support a written-down subset of it, with a plain fallback when a book's CSS goes beyond it.
- **One job per crate.** `folio-core` is the pure domain, `folio-epub` reads containers, `folio-ui` draws. Apps wire them. Each crate is easy to replace or delete (Rat Stack's cartridge test).
- **The fence.** Rules live in checks, not prose: strict clippy, crate boundaries, file-size limits, a debt ledger, a canary that proves the lints still bite, and hooks that refuse to be skipped. If a rule matters, it fails the build.
- **Headless first.** Rune renders to PNG without a display, so every screen has a test that runs on the computer before it runs on the phone.

This layout follows [Rat Stack](https://ratstack.sh/)'s ideas (VISION and AGENTS as the why and the law, a fence agents can't skip, cartridges, a debt ledger), translated from TypeScript and Effect to Rust and Rune.

## Not doing

Sync, accounts, DRM, the Play Store, fixed-layout and vertical CJK books (for now), RSVP speed reading.
