# Performance Benchmarking & Baseline

Date: 2026-12-21; touch latency (Q2) added 2026-12-22. The tables below it predate the 2026-12-22 build unless they say otherwise.  
Overarching target: **120 FPS** (`8.33 ms` frame budget), zero idle redraws (DoD Q1), touch-to-page `p95 <= 50 ms` (Q2), cold start `<= 2 s` and book open `<= 1 s` (Q3), `<= 5%/h` battery (Q4), zero crashes in sustained reading (Q5).

Machine-readable budgets live in [perf-budgets.json](perf-budgets.json). Baseline JSON outputs live in `docs/perf-baseline/`.

## How to reproduce

### 1. Stress corpus
```sh
python3 scripts/generate-stress-epub.py
```
Generates `corpus/stress-heavy.epub` (deterministic seed `20261221`, **16.28 MiB**, 25 dense chapters, 2,642 blocks, 206,397 words / 1,723,299 chars, 8 high-res 24-bit PNG plates at `1600x2200` / `1920x1440`, 12 complex SVG vector diagrams, footnotes, lists, and complex CSS).

### 2. Host EPUB loading, pagination, reflow, I/O, and leak check
```sh
cargo run --release -p folio-cli -- bench corpus/stress-heavy.epub \
  --json docs/perf-baseline/host-stress-heavy.json \
  --check docs/perf-budgets.json
```
Exit code is non-zero if any `host_stress` budget in [perf-budgets.json](perf-budgets.json) regresses.

### 3. Rune headless 120 FPS traces (frame CPU, layout nodes, glyphs, animations)
Release builds require `--features rune/tooling` so `rune-host` enables headless CLI flags:
```sh
cargo build --release -p folio --features rune/tooling
FOLIO_BOOK=corpus/stress-heavy.epub ./target/release/folio \
  --scene reading-light --frames 24 --fps 120 --settle --trace /tmp/trace.jsonl
```

### 4. Android telemetry (read-only `adb` profiling helper)
```sh
scripts/perf-android.sh specs
scripts/perf-android.sh prepare
scripts/perf-android.sh reset
scripts/perf-android.sh idle 30
scripts/perf-android.sh cpu 20
scripts/perf-android.sh sf-latency   # Targets SurfaceView ... (BLAST)#0 layer
scripts/perf-android.sh meminfo
scripts/perf-android.sh gpu
scripts/perf-android.sh io-power
scripts/perf-android.sh crashes
```
Because Rune renders onto a `SurfaceView` (`SurfaceView - app.folio/app.folio.FolioActivity@... (BLAST)#0`), **`SurfaceFlinger --latency` on the BLAST layer is the authoritative frame-pacing source**, not `dumpsys gfxinfo` (which only sees the thin Android View host window).

---

## Test hardware & honest limitations

| Platform | Specs | Key constraint |
|---|---|---|
| **Host** | Intel Core i5-3470 (4 cores, 3.20 GHz), 7.1 GiB RAM, headless Linux | No physical compositor; wall-clock fps in `--trace` reflects offscreen software/driver path, while `frame cpu` reflects actual UI/layout/encode CPU time. |
| **Android device** | Samsung Galaxy A12 (`SM-A125F`), Android 12 (SDK 31), Linux 4.19.188, 8 cores, 3.84 GB RAM, `720x1600` (`300 dpi`, `1.875x`), PowerVR Rogue GE8320 (OpenGL ES 3.2) | **Panel is capped at 60.0 Hz (`16.667 ms` vsync, no 120 Hz mode).** Release checks run on this phone (owner's decision, 2026-12-22). |

Feature & counter caveats:
- **Partial redraw is off on Android** (`WholeFrames` in `apps/folio/src/lib.rs`). On the A12's PowerVR GE8320, Rune's partial frames left old rows on screen after a scroll. Every frame that changes is now drawn whole; frames that wouldn't change are still skipped.
- **Non-root Android counters:** `/proc/<pid>/io` returns `Permission denied`; `dumpsys gpu` reports an empty GPU memory map (`GL mtrack` / `EGL mtrack` in `dumpsys meminfo` are available); `simpleperf stat` fails with `Permission denied` on non-debuggable/non-profileable release builds; live `batterystats` discharge mAh reads `0 mAh` while USB-connected.

---

## Host baseline (`folio-cli bench`, release)

| Book | Size | Chapters | Blocks | Words | `epub_open` | `load_full` | `library_add` | Ragged total / p95 / max | Justified total / p95 / max | Peak RSS | 5-cycle growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `pg-alice.epub` | 185 KB | 15 | 866 | 29,580 | 0.64 ms | 22.15 ms | 2.86 ms | 453.5 / 44.7 / 89.7 ms (143 p) | 794.0 / 72.5 / 80.2 ms (141 p) | 22.2 MB | +160 KB |
| `pg-pride-and-prejudice.epub` | 23.7 MB | 9 | 2,528 | 130,247 | 26.12 ms | 114.17 ms | 347.14 ms | 1,515.0 / 286.8 / 300.8 ms (637 p) | 2,843.8 / 493.2 / 619.5 ms (628 p) | 89.3 MB | **0 KB** |
| `stress-heavy.epub` | 16.3 MB | 25 | 2,642 | 206,397 | 17.82 ms | 127.62 ms | 238.01 ms | 3,432.3 / 141.0 / 145.7 ms (1,346 p) | 4,023.1 / 166.2 / 190.0 ms (1,332 p) | 69.5 MB | **0 KB** |

Reflow latency on `stress-heavy.epub` chapter 0 (~57–63 pages):
- `theme_dark`: **133.45 ms** (cold shaping at new size/weight; since 2026-12-22 a theme changes only colours, so nothing is laid out again)
- `rotate_landscape` (`892x412`): **132.06 ms**
- `face_source_serif`: **143.26 ms**
- **`narrow_384dp` (warm shaping cache): `3.93 ms` (34x faster!)**

`narrow_384dp` is measured in a window's own text engine since 2026-12-22, five times, and the median kept. The engine for measuring outside a window drops text every 64 calls, so the old figure depended on how many calls came before it: 2 to 30 ms on `main` for the same code.

`peak_hwm` of the small book is mostly the program itself (code, fonts), not the reader's data (about 4 MB). The same binary reads up to 3 MB apart depending on how the file sits in the page cache. Compare builds made and run the same way, and expect half a megabyte of noise.

`load_read_bytes` from `/proc/self/io`: `16,556,032 B` (`stress-heavy`), `24,489,984 B` (`pg-pride-and-prejudice`), `2,433,024 B` (`pg-alice`). `write_bytes` reports `0` because temp-file writes stay in the Linux page cache without forced writeback.

---

## Rune headless 120 FPS baseline (frame budget = `8.33 ms`)

| Scene | Frames | Wall time (FPS) | First frame | Frame CPU p50 | Frame CPU p95 | Frame CPU max | >8.33 ms after first | Nodes / Glyphs |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `stress-reading-light` | 24 | 1.06 s (22.6) | 179.84 ms | 0.362 ms | 1.030 ms | 179.84 ms | 0 / 23 | 7 / 992 |
| `stress-reading-menu` (`backdrop_blur(6.0)`) | 24 | **2.82 s (8.5)** | 315.66 ms | 0.735 ms | 1.469 ms | 315.66 ms | 0 / 23 | 56 / 1,158 |
| `reading-images` (plate) | 24 | 1.01 s (23.9) | 358.73 ms | 0.370 ms | 0.788 ms | 358.73 ms | 0 / 23 | 10 / 459 |
| `activity` (365-day grid) | 24 | 0.29 s (83.7) | 29.30 ms | 0.411 ms | 1.347 ms | 29.30 ms | 0 / 23 | 409 / 168 |
| `library` (cards) | 24 | 0.35 s (68.2) | 11.23 ms | 0.540 ms | 1.580 ms | 11.23 ms | 0 / 23 | 26 / 103 |
| `stress-pure-turns` (scripted) | 120 | 1.78 s (67.5) | 16.06 ms | 0.226 ms (anim 0.961) | 1.085 ms (anim 1.348) | **156.65 ms** | **1 / 119** | 5 / 108 |
| `stress-turns + menu blur` (scripted) | 120 | **12.10 s (9.9)** | 16.04 ms | 1.063 ms (anim 1.131) | 1.327 ms (anim 1.327) | **172.75 ms** | **1 / 119** | 56 / 1,158 |

Key takeaways:
- Steady-state animation CPU is **~1.0 ms p50 / ~1.35 ms p95** — well inside the **`8.33 ms`** 120 FPS budget.
- The first animated turn after launch incurs a one-time **156.7 ms** spike; the subsequent turn drops to **4.43 ms**.
- `backdrop_blur(6.0)` on the menu scrim makes headless 120-frame wall time **6.8x slower** (`12.10 s` vs `1.78 s`) and static menu wall time **2.66x slower** (`2.82 s` vs `1.06 s`).

---

## Android baseline (`SM-A125F`, 60 Hz panel)

### Loading & idle (DoD Q1, Q3)
- Cold start `Displayed` (reopening 23.7 MB `pg-pride-and-prejudice.epub`): **`1,336 ms`** (within Q3 `<= 2,000 ms`).
- Cold start `Displayed` (with failed `file://` intent fallback to Pride & Prejudice): **`1,250 ms`**.
- Static reading idle (30 s): **`0` frames drawn**, **`0.0%` CPU** (Q1 PASS).
- Static Home library idle (10 s): **`0` frames drawn** (Q1 PASS).
- Backgrounded after pressing Android Home (5 s): **`0.0%` CPU**.

### Rendering & responsiveness (`SurfaceView ... (BLAST)#0`, 16.667 ms vsync)

| Workload | Active intervals | Mean | p50 | p95 | p99 | Max | Effective FPS | >20 ms | >33.3 ms | Pipeline p50 / p95 / max |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `pg-pride-and-prejudice` rapid turns | 125 | 19.05 ms | — | — | — | 50.04 ms | 52.49 | 15 (12.0%) | — | — |
| `stress-heavy` rapid turns | 125 | 18.25 ms | 16.66 ms | 33.31 ms | 33.33 ms | 49.98 ms | 54.79 | 11 (8.8%) | 2 (1.6%) | 32.9 / 43.7 / 61.9 ms |
| **Menu (`backdrop_blur`) + 4 themes + 6 fonts** | 119 | **23.15 ms** | 16.69 ms | 33.49 ms | **41.21 ms** | 50.00 ms | **43.20** | **44 (37.0%)** | **14 (11.8%)** | **45.9 / 62.9 / 84.8 ms** |
| Activity open (365-day grid) | 37 | 19.35 ms | 16.68 ms | 33.22 ms | 33.31 ms | 33.52 ms | 51.69 | 6 (16.2%) | 1 (2.7%) | 38.0 / 53.5 / 61.8 ms |
| Activity drag | 37 | 19.36 ms | 16.66 ms | 33.32 ms | 33.32 ms | 33.51 ms | 51.66 | 6 (16.2%) | 1 (2.7%) | 26.6 / 37.0 / 37.4 ms |

*(First row predated adding `p50/p95/p99` and `pipeline_*` fields to `scripts/perf-android.sh`.)*

### Touch to new page (DoD Q2) — **not met on the A12**

`scripts/touch-latency.py` on a `touch-trace` build, 2026-12-22, `stress-heavy.epub`. From the lift's own timestamp to the display showing the new page; the panel's scan before Android sees the finger is not included.

| Build | Taps p50 / p95 / max | Swipes p50 / p95 | All, p95 |
|---|---:|---:|---:|
| Before | 81.1 / 114.1 / 230.6 ms | 64.6 / 65.2 ms | 114.1 ms |
| Place and log written on their own thread, no frames for touches that change nothing | 79.1 / 81.4 / 97.3 ms | 47.4 / 63.8 ms | 81.4 ms |
| New page solid from its first frame | **63.7 / 65.2 / 65.5 ms** | **46.9 / 63.5 ms** | **65.2 ms** |

The target is 50 ms, so this misses by one refresh of a 60 Hz screen. A turn costs 3 ms to reach the app, up to 17 ms waiting for the next refresh, 15–19 ms of CPU, then the GPU and the compositor. Showing it one refresh sooner needs CPU and GPU together under about 17 ms. The next thing to try is building the neighbouring pages before the touch.

Four of 15 swipes had no display time from the driver and are left out of the figures.

With the page number and the blurred menu added (same day): taps 63.9 / 64.7 / 114.1 ms, swipes 47.6 / 64.2 ms, all p95 **64.7 ms**. Nothing lost, still one refresh short.

### Still page (DoD Q1)

A turn draws about 20 frames, the page number's fade draws the rest up to 2.5 s later, and then the page is still: **0 frames in 40 s**. This is counted on the reading surface. Earlier figures here came from `gfxinfo`, which sees only the window around that surface (1 frame for a turn that drew 21), so `perf-android.sh idle` now asks SurfaceFlinger.

### Menu over a blurred page

Three openings and closings of the menu on the A12, 2026-12-22, intervals between frames:

| Build | Mean | p50 | p95 | Max |
|---|---:|---:|---:|---:|
| No blur, tinted pane over the page | 19.6 ms | 16.7 ms | 33.3 ms | 34 ms |
| Blur growing over 0.16 s, tinted pane | 34.2 ms | 33.3 ms | 83.3 ms | 117 ms |
| Blur at once, tinted pane | 29.0 ms | 33.3 ms | 33.6 ms | 50 ms |
| **Blur at once, the page itself fainter (no pane)** | **18.4 ms** | **16.7 ms** | 33.4 ms | 34 ms |

### CPU breakdown (`/proc/<pid>/stat`, 8-core device)
- Idle (10 s) & Background (5 s): **`0.00 s` (`0.0%` of 1 core)**.
- `pg-pride-and-prejudice` rapid turns (20 s): `6.23 s` (`31.15%` of 1 core); main thread `3.78 s`, `RenderThread` `0.03 s`; ~`2.2 s` in transient worker threads (image decoding).
- `stress-heavy` rapid turns (20 s): `5.26 s` (`26.3%` of 1 core); main thread `4.01 s` (**76%**), `rune present` `0.84 s` (4.2% of 1 core).
- Menu blur + themes + fonts (14 s): `2.70 s` (`19.29%` of 1 core); main thread `2.22 s` (**82%**), `rune present` `0.36 s`.

### Memory, GPU mtrack, and sustained stability (DoD Q5)

| Checkpoint | Total PSS | Total RSS | Native Heap | Java Heap | Graphics | `GL mtrack` | `EGL mtrack` |
|---|---:|---:|---:|---:|---:|---:|---:|
| Cold launch (`pg-pride-and-prejudice`) | 145.7 MB | 215.9 MB | 72.1 MB | 1.5 MB | 46.3 MB | 24.9 MB | 21.4 MB |
| After P&P rapid turns | 177.2 MB | 247.6 MB | 76.3 MB | 2.3 MB | 68.9 MB | 56.6 MB | 12.4 MB |
| Warm open `stress-heavy` Plate 1 | **208.3 MB** | **278.3 MB** | **117.7 MB** | 1.5 MB | 60.7 MB | 45.3 MB | 15.4 MB |
| After `stress-heavy` rapid turns | 198.7 MB | 269.8 MB | 91.7 MB | 2.4 MB | 74.6 MB | 62.2 MB | 12.4 MB |
| Switch cycle 1 (ending on `alice`) | 144.1 MB | 216.0 MB | 53.2 MB | 1.9 MB | 55.6 MB | 43.2 MB | 12.4 MB |
| Switch cycle 2 (ending on `alice`) | 144.1 MB | 216.1 MB | 53.2 MB | 1.9 MB | 55.6 MB | 43.3 MB | 12.4 MB |
| Switch cycle 3 (ending on `alice`) | 151.9 MB | 223.8 MB | 58.9 MB | 1.9 MB | 57.3 MB | 44.9 MB | 12.4 MB |
| Return to Home library | **128.7 MB** | 200.6 MB | **38.1 MB** | 1.8 MB | 54.7 MB | 44.9 MB | 9.7 MB |
| After Activity open | 137.9 MB | 210.0 MB | 45.3 MB | 1.8 MB | 56.2 MB | 46.5 MB | 9.7 MB |

- **No unbounded leak detected:** Native Heap drops back to `38.1 MB` on Home; cycles 1–2 match to within `7 KB`. `GL mtrack` settles around `44–46 MB` (Rune retains atlas/texture allocations for warm reopens rather than freeing them on close).
- **Crashes (`logcat -b crash`):** `0` across all phases (note: an earlier unrelated Android 12 `libhwui` `JankTracker` SIGABRT flake was seen once during cold launch on a prior run).

---

## Top bottlenecks & prioritized next optimizations

1. **Menu blur: fixed.** `backdrop_blur(6.0)` over the page dropped 37.0% of frames on the PowerVR GE8320 (and that driver never made the copy it needs). The page's own layer now blurs once and is reused, with no pane over it: see "Menu over a blurred page".
2. **Cold text shaping & synchronous full-chapter pagination on main thread (`crates/folio-ui/src/book.rs`):** `133–620 ms` cold (vs `3.93 ms` warm). Paginate only the visible page window synchronously or move full-chapter pagination off the UI thread (DoD Q3), and pre-warm the active face.
3. **First-turn animation spike (`156.7 ms` in Rune headless trace):** Investigate shader/pipeline warmup or transition initialization so the very first turn matches subsequent turns (`~1.0–4.4 ms`).
4. **GL texture/atlas retention on close (`~45 MB` on Home):** Add a memory-pressure/on-close eviction hook once Rune exposes one.
5. **Android UI & SVG findings observed during testing:**
   - Error banner `"That file could not be read."` renders overlapping body text at the bottom of the reader when an unreadable intent arrives while a book is open.
   - Menu bottom buttons (`Library`, `Reading activity`) sat clipped to ~69 px height just above the 3-button nav bar while transitioning into non-immersive insets.
   - Adding `<profileable android:shell="true" />` (separate review) would unlock `simpleperf` CPU flamegraphs on non-root release APKs.

---

## Automated scenario suite & CI/CD

- **Scenario registry:** `perf/scenarios.json` defines 13 scenarios: 8 enforced in CI (`small_doc_load_paginate`, `large_doc_load_paginate`, `complex_stress_doc`, plus 5 Rune headless 120 FPS scenes including scripted rapid page turns), 2 dedicated-Android-runner scenarios (`device_startup_idle_turns_mem`, `extended_soak_4h`), and 3 marked blocked in the registry from before scrolling and highlights existed (`continuous_scroll_reading`, `rapid_zoom_and_pan`, `content_editing_highlights`).
- **Deterministic fixtures:** `scripts/generate-stress-epub.py --profile small|large|stress` builds all three tiers offline with fixed seeds.
- **Runner:** `scripts/perf-suite.py` executes warm-up + repeated runs (`--warmup 1 --runs 3`), computes median / min–max / CV%, enforces **both** absolute budgets and relative-to-baseline regression tolerances (`+20%` timing with `2 ms` floor, `+10%` memory with `1 MB` floor), writes JSON + Markdown reports, and appends JSONL history.
- **CI workflow:** `.github/workflows/perf.yml` runs on relevant PRs and pushes to `main`, posts the Markdown summary to `$GITHUB_STEP_SUMMARY`, retains artifacts for 90 days, fails the build on any violation or regression, and includes a disabled `android-device-template` job for a future self-hosted S24 FE runner.

Re-run locally:
```sh
python3 scripts/perf-suite.py \
  --scenarios perf/scenarios.json \
  --cli-bin ./target/release/folio-cli \
  --rune-bin ./target/release/folio \
  --baseline docs/perf-baseline/suite-baseline.json \
  --out /tmp/perf-report.json \
  --markdown /tmp/perf-report.md \
  --history docs/perf-baseline/history.jsonl
```
Pass `--update-baseline` only after intentionally reviewing and approving a new baseline.

### Two-tier budgets (`gate` vs `target`)
Each metric in `perf/scenarios.json` has:
- **`gate`** (hard CI failure): stops regressions immediately against current verified baselines plus small noise headroom (plus relative regression tolerances: `+20%` timing with `2 ms` floor, `+10%` memory with `1 MB` floor).
- **`target`** (engineering goal): reported as `PASS (over target)` until the corresponding optimization lands—e.g. `< 1,000 ms` cold start, `<= 1.5 ms` animating CPU p95, `0%` idle, `< 120 ms` cold reflow, `< 4 ms` warm reflow, `<= 16.66 ms` p95 frame interval, `<= 25 ms` (120 Hz) / `<= 33.3 ms` (60 Hz) pipeline p95, `<= 5%` menu blur drop rate on A12 (`<= 1%` on S24 FE).

Android memory uses 4 buckets in `docs/perf-budgets.json`: empty Home Native Heap `<= 50 MB`, per-fixture peaks (small `<= 40 MB`, large `<= 64 MB` / `50 MB` target, stress `<= 100 MB` host RSS and `<= 200 MB` target Android PSS), near-zero leak/retention growth (`<= 2 MB` host gate / `<= 512 KB` target), and Home `GL mtrack` target `<= 30 MB`.


