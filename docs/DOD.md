# EPUB Reader — Definition of Done

Status: draft v0.3, 2026-12-21. This document says what the app must do and how we'll check it, not how it's built.

**Goal:** the best app for reading EPUB books on Android over long sessions: comfortable on the eyes, easy to stay absorbed in, and good at showing you how much you read.

**Decided (v0.3):**
- Device: **Samsung Galaxy S24 FE** (6.7" OLED, 1080×2340, ≈385 ppi, adaptive 60–120 Hz) is the phone Folio is designed for. v1's acceptance checks run on the **Galaxy A12** (SM-A125F) kept for testing (owner's decision, 2026-12-22).
- Books: **English-only EPUB files** kept in the phone's folders. Tapping one in Samsung My Files opens it straight into the book.
- Personal app, **local only**: no accounts, no sync, no Play Store.
- **Rune for everything**, including the book renderer. Readium, KOReader's crengine and Rune live in `~/code/OSS/` for reference.
- Light and dark modes are both first-class. Blue-light options and Bionic Reading mode are in.
- Fixed-layout and vertical CJK come later.

Evidence behind each requirement is in `docs/research/`:

| File | Covers |
|---|---|
| [01-visual-ergonomics](research/01-visual-ergonomics.md) | eye strain, polarity, brightness, blue light, sleep, flicker, breaks |
| [02-typography](research/02-typography.md) | size, line length, spacing, fonts, justification, dyslexia fonts, Bionic |
| [03-comprehension-attention](research/03-comprehension-attention.md) | screen vs paper, paging vs scrolling, distraction, progress, highlights, habits |
| [04-platform-and-rune](research/04-platform-and-rune.md) | EPUB spec, competitors, Android APIs, what Rune can and can't do |

Reference code (`~/code/OSS/`):

| Repo | Borrow |
|---|---|
| `readium-css` | user-settings model, USER > PUBLISHER cascade, typography defaults, pagination approach |
| `readium-kotlin-toolkit` | EPUB parsing, locators/CFI, publication model, search, TTS flow |
| `crengine` | KOReader's own EPUB/CSS renderer: the closest precedent for writing our own; hyphenation, CSS subset choices |
| `rune`, `anomaly-rune-ui` | the UI framework and component patterns we build on |

---

## How to read this

- **MUST**: v1 doesn't ship without it. **SHOULD**: v1 unless it costs too much. **COULD**: later.
- Every requirement has an **acceptance check**. A requirement is done only when its check passes.
- Evidence tags: **[S]** strong (meta-analysis, replicated), **[M]** moderate, **[W]** weak or convention, **[std]** a standard (WCAG, Android, W3C), **[pref]** your preference, chosen regardless of evidence.
- "Default" means what a fresh install does. Everything adjustable is saved per book, with a global default.

## Design principles

1. **Defaults carry most of the value.** Defaults come from the evidence; everything stays adjustable.
2. **The reader always wins.** User settings override publisher CSS.
3. **Reduce light, not just colour.** Brightness matters more for eyes and sleep than tint, so dimming comes first and the blue-light filter works alongside it.
4. **Measure yourself.** People differ a lot, so the app logs your reading locally and lets you compare settings on your own data (section 7).
5. **Calm.** Nothing animates, pings or redraws unless you caused it.

---

## 1. Page and type (T)

| ID | Pri | Requirement | Acceptance check | Ev |
|---|---|---|---|---|
| T1 | MUST | Default body text has an on-screen **x-height of at least 1.5 mm** (≈0.25° at 35 cm; reading slows sharply below ~0.2°). | On the S24 FE (≈385 ppi), 1.5 mm ≈ 23 px x-height at the default display resolution. Measure from a screenshot. | S |
| T2 | MUST | Text size from 0.8× to at least 3× the default, in steps of 1 sp or finer. | Step through the range; every step reflows without clipping. | std |
| T3 | MUST | Switching font keeps **perceived size** constant: x-height changes by at most ±5%. | Same paragraph in every bundled font; compare x-heights. | M |
| T4 | MUST | Line height defaults to **1.4–1.5**, range 1.2–2.0. | Inspect default; limits enforced. | M |
| T5 | MUST | Line length targets **45–75 characters**, default ~60. Above 75 (landscape) use wider margins or 2 columns. Never shrink the font to hit a target. | Average characters per line across sizes and orientations ≤ 75. | M |
| T6 | MUST | Letter spacing (0 to +0.12 em, extended to +0.35 em) and word spacing controls; adding letter spacing adds at least as much word spacing. | Layout survives WCAG 1.4.12 values with no overlap. | M/std |
| T7 | MUST | Left-aligned (ragged right) by default; justified is an option and turns on hyphenation with it. | On justified pages, 95th-percentile word gap ≤ 2× normal word space. | W |
| T8 | MUST | **Dictionary hyphenation** for English (US and UK patterns, picked from the book's language tag), using Knuth-Plass line breaking. Rune doesn't have dictionary hyphenation yet, so we build it (Liang patterns, as in crengine and TeX). | Hyphenation matches a reference word list ≥ 99%; justified pages pass T7's check. | M |
| T9 | MUST | Paragraph style is one choice: **indent** (1–1.5 em) **or** spacing (0.5–1 line), not both by default. | Visual check. | W |
| T10 | MUST | Side margins ≥ 5% of width (≥16 dp); adjustable. | Measure. | W |
| T11 | MUST | 6–8 bundled text faces (low- and high-contrast serif, humanist sans, a familiar system face) plus imported .ttf/.otf fonts. | Import a font and read with it. | M |
| T12 | SHOULD | **"Find my font" test**: short timed passages per font with a comprehension question; suggests your fastest, not your favourite. | Repeat the test; the suggestion is stable. | M |
| T13 | SHOULD | Font weight slider (≈300–500) with variable fonts. | Visual check across range. | W |
| T14 | MUST | **User settings override publisher CSS**, with a per-book "use publisher formatting" toggle. | A book with `!important` font-size still obeys you. | std |
| T15 | SHOULD | **Bionic Reading mode**: bolds the start of each word. Off by default; per-book toggle; adjustable bold fraction (≈30–60% of each word) and bold weight. Works with every font and theme, and with highlights and search. Section 7 compares your speed with it on and off. | Toggle on any page with no relayout jump beyond the current page; highlights stay on the same words. | pref (studies found no speed gain; we measure yours) |

## 2. Light, colour and themes (V)

| ID | Pri | Requirement | Acceptance check | Ev |
|---|---|---|---|---|
| V1 | MUST | **Light and dark modes, both first-class**. Theme follows the system by default, with manual Light / Dark override. Light: ≈#1A1A1A on off-white ≈#F7F5F0. Dark: soft off-white ≈#D9D4CC on true black (owner's call, 2026-12-21: one dark theme, the pitch-black one). | Switch system theme; the app follows instantly without losing position. | S / pref |
| V2 | MUST | Additional themes: **Sepia** and **Night** (warm brownish text ≈#C8B296 on true black, for low blue at night). Custom themes allowed. | Dark and Night show no visible smearing on page turn at minimum brightness (slow-motion video). | W |
| V3 | MUST | Every built-in theme has body-text contrast **≥ 7:1**; custom themes warn below 4.5:1. | Automated contrast check on each theme. | std |
| V4 | MUST | **A theme changes colours and nothing else**: size, weight and layout are the same in every theme (owner's call, 2026-12-22; dark text was a size step larger and heavier before, which moved every page). | Switch through the themes; every word stays where it is. | pref |
| V5 | MUST | **Blue-light filter**: a warmth slider (off → ≈2700 K) that applies to the page and the app's UI, with a quick toggle in the reading menu. Settings mention that Samsung's own Eye Comfort Shield stacks on top, so with both on, pages will look warmer than either one alone. | Measure the page's white point at each slider end; blue channel drops as warmth rises. | pref / W |
| V6 | MUST | **Scheduled blue-light filter**: on at a set time or at sunset (computed on the device, no network), fading in over ~15 min. | Set a schedule; filter turns on and off on time. | pref |
| V7 | MUST | **In-app brightness** (edge swipe), independent of system brightness, that goes **below the system minimum** by darkening the page instead of the backlight. | Lowest in-app level is darker than the system minimum. | W |
| V8 | MUST | **Bedtime mode** combines the warmth filter with dimming (dimming does most of the sleep work, per the research). | Bedtime luminance ≤ 30% of daytime at the same setting. | S (dose) |
| V9 | SHOULD | Optional auto-brightness from the light sensor (target ≈ 0.47 × lux + 21 cd/m², clamped 20–150). | Readings at 0, 25, 100, 500 lx within ±25% of target. | M |
| V10 | SHOULD | Optional auto-dark when ambient light stays below ~10 lux (with hysteresis). | No flapping at the threshold. | M |

## 3. Reading flow and place-keeping (N)

| ID | Pri | Requirement | Acceptance check | Ev |
|---|---|---|---|---|
| N1 | MUST | **Paginated by default**; continuous scroll available per book. | Fresh install opens paged; mode persists. | M |
| N2 | MUST | Page turns are **instant**, or a slide/fade ≤ 150 ms. No page curl by default. | Page turn finishes within 150 ms with no dropped frames. | W |
| N3 | MUST | **Stable pages**: the same position lands on the same page after rotate-and-back, reopen, or theme change. | Automated: record position, rotate twice, compare. | M |
| N4 | MUST | Position is never lost: reopening returns to the exact sentence, even after a crash or force-stop. | Kill the app mid-book 20 times; position restored every time. | — |
| N5 | MUST | Always-available **sense of place**: thin progress bar, plus chapter marks on the scrubber. Each turn shows the page's number in its chapter in the middle of the bar, which fades by itself after a few seconds (owner's call, 2026-12-22). Can be hidden. | UI check; once the number is gone, Q1 holds. | M |
| N6 | MUST | **Jump back**: after any jump (TOC, link, footnote, search, scrubber), one tap returns. | Follow 5 links, return through all of them. | W |
| N7 | MUST | **Footnotes open in a popup** over the page. | Books with `epub:type="noteref"` and plain-link notes. | std |
| N8 | MUST | Full-text search within a book, with results in context. | Search a 1 MB book; results in < 1 s. | — |
| N9 | SHOULD | **Re-entry cue**: after being away more than 30 s, the last sentence read is briefly marked. | Background 1 min; cue shows, then fades. | M |
| N10 | SHOULD | Offline dictionary lookup on long-press, as an overlay covering ≤ 40% of the screen. | Lookup in airplane mode. | M |

## 4. Attention and notifications (A)

| ID | Pri | Requirement | Acceptance check | Ev |
|---|---|---|---|---|
| A1 | MUST | **Immersive mode**: no status bar, navigation bar or app chrome while reading. A centre tap brings chrome back. | Visual check on gesture and 3-button navigation. | std |
| A2 | MUST | **"Silence notifications while reading" toggle** in the reading menu and settings. When on, the app turns on Android Do Not Disturb when a book opens and restores your previous DND state when you leave the book or the app. Option for it to apply automatically to every reading session. | Open a book: DND on. Leave: DND back to what it was, including if the app is killed (restored on next launch). | M |
| A3 | MUST | DND allows your starred contacts and alarms through by default (configurable), so a real emergency still reaches you. | Test call from a starred contact during reading. | — |
| A4 | MUST | The app itself sends no notifications. | Read 1 h; zero app notifications. | M |
| A5 | MUST | Screen stays on while reading and turns off after a set idle time (default 10 min without a page turn). | Idle page; screen sleeps on schedule. | std |
| A6 | SHOULD | Optional break reminder every 30–60 min, off by default. Shown in-app, not as a notification. | Setting works. | W |

## 5. Progress, time and the reading chart (P)

| ID | Pri | Requirement | Acceptance check | Ev |
|---|---|---|---|---|
| P1 | MUST | **Reading activity chart, GitHub-style**: one square per day for the past year, coloured by minutes read that day (5 shades from none to a lot). Tap a day to see minutes, pages, and which books. | Seeded data renders correct colours; tapping a day shows the right totals. | pref |
| P2 | MUST | Shade thresholds adapt to your own history (quartiles of your active days), so the darkest shade means "a big day for you". Fixed thresholds as an option. | Change history; thresholds update. | pref |
| P3 | MUST | Above the chart: total time this year, current and longest run of reading days, and daily average. | Numbers match the log. | pref |
| P4 | MUST | Only **active reading time** counts: time on a page counts up to a cap (default 3 min per page), so leaving the book open while you're away doesn't inflate the chart. | Leave a page open 20 min; ≤ 3 min logged. | — |
| P5 | MUST | Time left in chapter and book uses **your own pace** (median, outliers removed); before calibration, 238 wpm (non-fiction) / 260 wpm (fiction). | A simulated fixed-pace session converges within 10% after 10 pages. | S |
| P6 | MUST | The time-left estimate is smoothed and doesn't jump up while you read (≤ 10% rise per session). | Log check. | M |
| P7 | SHOULD | Per-book stats: total time, sessions, average speed, finish date estimate. | Matches log. | — |
| P8 | COULD | Daily goal in minutes, shown as a ring on the chart. Missing a day is never punished. | UI check. | M |

## 6. Highlights and notes (H)

| ID | Pri | Requirement | Acceptance check | Ev |
|---|---|---|---|---|
| H1 | MUST | Highlight or add a note in **≤ 2 taps** after selecting text. Several colours. | Task timing. | — |
| H2 | MUST | Highlights survive font, size, theme and Bionic changes; anchored by EPUB CFI. | Change every setting; highlights stay on the same words. | std |
| H3 | MUST | **Export** highlights and notes to Markdown and JSON (book, chapter, location). | Export, re-import JSON, compare. | — |
| H4 | COULD | Review that turns highlights into recall prompts at growing intervals (~1 day, 1 week, 1 month). | Prompts on schedule. | S |

## 7. Reading log and self-experiments (R)

Everything here stays on the phone in a local database. It powers the chart, the time-left estimates and the comparisons below.

| ID | Pri | Requirement | Acceptance check | Ev |
|---|---|---|---|---|
| R1 | MUST | **Session log**: start/end, active minutes, pages and words read, book, time of day. | Read 3 sessions; log matches. | — |
| R2 | MUST | **Settings log**: the reading settings in effect for every page (font, size, spacing, theme, warmth, brightness, Bionic on/off, ambient light), so any measurement can be split by setting. | Change settings mid-session; the log shows the change at the right page. | — |
| R3 | MUST | **Friction log**: page-turn undos, back-turns within 2 s (likely accidental), dictionary lookups, re-reads (turning back more than 1 page). | Seed events; counts correct. | — |
| R4 | SHOULD | **Compare view**: reading speed and session length split by one setting at a time (e.g. Bionic on vs off, font A vs B, light vs dark), with sample size and a plain-language confidence note ("not enough data yet" until ~10 sessions each). | Seeded data gives the expected comparison. | — |
| R5 | COULD | **Experiment mode**: alternate a setting by day (e.g. Bionic on even days) for 2–4 weeks, then show the result. Alternating removes most of the bias from choosing a setting to suit your mood. | Schedule runs; result shows. | M |
| R6 | MUST | Export the whole log as CSV/JSON; delete it with one action. | Export opens in a spreadsheet; delete leaves no rows. | — |

**What the log can and can't tell you**

- **Good at:** how much you read and when; reading speed (words per minute is reliable once a session has a few pages); which settings you actually use; how long sessions last under each setting; how often pages get turned by accident.
- **Partly:** comfort. Longer sessions and fewer breaks under a setting suggest it's comfortable, but the book, time of day and your mood also change session length. Experiment mode (R5) is how we get past that.
- **Can't:** eye strain directly, or comprehension. Speed can go up while understanding goes down. Measuring comprehension would need quiz questions, so it's limited to the font test (T12).
- **One person's data is noisy.** Expect real conclusions only after a few weeks per comparison, and only for differences bigger than about 10% in speed.

## 8. Touch and handling (I)

| ID | Pri | Requirement | Acceptance check | Ev |
|---|---|---|---|---|
| I1 | MUST | Tap zones: ~30% on the left goes back, ~30% on the right goes forward. The middle and the foot of the page (an upside-down T) never turn it: a tap there opens the menu, and a swipe that starts at the foot or the very top is left to Android (owner's call, 2026-12-22). Configurable and mirrorable. Zones ≥ 48 dp. | UI check both hands; swiping up to the home screen turns nothing. | std |
| I2 | MUST | **Volume keys turn pages** (optional, with an invert option). | Hardware test. | W |
| I3 | MUST | **Accidental-turn guard**: ignore very short touches (< ~50 ms), palm contact at the edges and multi-touch. | Hold the phone naturally 10 min; target 0 accidental turns (R3 tracks it over time). | M |
| I4 | SHOULD | Undo the last page turn or jump. | UI check. | W |
| I5 | MUST | Reading menu controls sit in the thumb-reachable lower part of the screen. Orientation lock persists. | One-handed reachability check. | M |

## 9. Books and library (L)

The renderer is our own, built on Rune. It supports a **defined subset of CSS** (like KOReader), and books that use more than that still have to be readable.

| ID | Pri | Requirement | Acceptance check | Ev |
|---|---|---|---|---|
| L1 | MUST | Opens **reflowable EPUB 2 and EPUB 3** without DRM: XHTML, the CSS subset below, embedded fonts, images, SVG images, tables, lists, the table of contents. | A corpus of ≥ 50 real books (Standard Ebooks, Project Gutenberg, your own library) opens with no crashes and no missing text. | std |
| L2 | MUST | **CSS subset, written down** as a supported-properties list: box model, margins/padding, text properties, fonts and @font-face, display block/inline/inline-block/list-item/table, floats for images, page-break properties, basic selectors. Unsupported properties are ignored, never fatal. | Every property on the list has a test page; a "kitchen sink" CSS book renders legibly. | — |
| L3 | MUST | **Graceful fallback**: when a book's CSS breaks layout, one tap switches that book to "plain" mode (our styles only, keeping headings, emphasis, images and lists). | Deliberately broken test book is readable in plain mode. | — |
| L4 | COULD | Right-to-left and mixed bidi text (you read English only; Rune's bidi support makes this cheap later). | Arabic and Hebrew test books. | std |
| L5 | SHOULD | `page-list` (print page numbers). | Test book. | std |
| L6 | COULD | MathML, fixed-layout EPUB, vertical CJK. | — | std |
| L7 | MUST | **Tap an EPUB anywhere, it opens.** Tapping a `.epub` in Samsung My Files (or any file manager, browser download or chat app) opens it straight into the reading view: no import dialog, no library screen, no confirmation. The app registers for `application/epub+zip` and for `.epub` files sent as a generic type (`application/octet-stream`), since file managers don't always send the right type. | From My Files, tap 5 different EPUBs: each opens to its first page (or your saved position) in one tap, cold and warm start, in ≤ 2 s. | pref |
| L7a | MUST | The first time you tap an EPUB, Android shows its one-time "Open with" chooser. Pick the reader and **Always**, and after that every EPUB opens with one tap. This step belongs to Android, not the app, and only happens once. | After choosing Always once, no chooser appears again. | std |
| L7b | MUST | A tapped book is **added to the library automatically**, with no extra step. The app copies the file into its own storage so it keeps working if the original is moved, renamed or deleted. Tapping the same file again (matched by content hash) reopens the existing copy at your saved position instead of adding a duplicate. | Tap a book, read 10 pages, tap it again from My Files: it opens at page 10, and the library has one copy. Delete the original: the book still opens. | pref |
| L7c | SHOULD | Also: open from the in-app file picker and the share sheet, and optionally watch a folder (e.g. Download) for new EPUBs. | Drop an EPUB in the watched folder; it appears in the library. | — |
| L8 | MUST | Library with covers, sort, search, collections, and reading status (to read / reading / finished). Smooth with 1,000 books. | Import 1,000 books; scrolls smoothly; search < 200 ms. | — |
| L9 | MUST | **Fully local**: no account, no network access at all (the app doesn't request the INTERNET permission). | Manifest check. | pref |
| L10 | MUST | Backup and restore of everything (positions, highlights, settings, reading log) to a single file. | Restore onto a fresh install; chart and positions match. | — |

## 10. Accessibility (X)

| ID | Pri | Requirement | Acceptance check | Ev |
|---|---|---|---|---|
| X1 | SHOULD | Text-to-speech read-aloud with the current sentence highlighted, 0.5–3× speed, continuing with the screen off. | Listen to a chapter with the screen locked. | M |
| X2 | SHOULD | App UI works at Android 200% font scale. | Screenshots at 200%. | std |
| X3 | COULD | TalkBack reads book text across pages (Rune has AccessKit support; we'd expose page text to it). | Read a chapter with TalkBack only. | std |
| X4 | COULD | OpenDyslexic as a font choice. | — | pref |

## 11. Speed, battery and quality (Q)

| ID | Pri | Requirement | Acceptance check | Ev |
|---|---|---|---|---|
| Q1 | MUST | **Zero frames drawn while a page is static.** High refresh rate only during turns and scrolling. | 0 frames over 60 s idle (gfxinfo/SurfaceFlinger). | M |
| Q2 | MUST | Touch to new page ≤ 50 ms (p95). | Input-to-frame tracing. | — |
| Q3 | MUST | A typical book opens in ≤ 1 s; cold start to text ≤ 2 s. Laying out a whole book for page counts happens in the background and never blocks reading. | Timed on your phone. | — |
| Q4 | MUST | One hour of reading at 50% brightness uses ≤ 5% battery (screen excluded where measurable). | Battery stats over a 1 h scripted session. | — |
| Q5 | MUST | No crashes in a 4-hour reading soak test. | Soak test. | — |
| Q6 | MUST | Headless tests: Rune can render to PNG without a display, so every rendering requirement (T1–T15, L1–L4) has a snapshot test that runs on the computer. | Snapshot suite runs in CI or locally in < 5 min. | — |

---

## Kept off by default (evidence is weak or negative)

These are available but don't ship switched on:

- **Bionic Reading** (T15): three studies found no speed gain. In as a mode you choose; section 7 shows whether it helps you.
- **Blue-light filter** (V5): the Cochrane review found no benefit for eye strain, and colour alone didn't change sleep in studies. In as a comfort option, scheduled if you want; bedtime mode pairs it with dimming.
- **Page curl**: no evidence it helps and it costs time.

Not building: RSVP / Spritz speed reading (hurts comprehension, reduces blinking), DRM books, sync, accounts.

---

## Release-level Definition of Done

A feature is done when:

1. Its acceptance check passes **on the test phone** (Galaxy A12), and its rendering snapshot tests pass headless (Q6).
2. It works in Light, Dark, Sepia and OLED Black, with the blue-light filter on and off, and in portrait and landscape.
3. It doesn't break page stability (N3), position restore (N4) or zero idle redraws (Q1). These are regression-tested on every change.
4. It works with no network.

**v1 is done** when every MUST passes, the 50-book corpus opens cleanly, and **you've read one full novel and one full non-fiction book in it** without reaching for another app.

---

## Open questions

None right now. Next step: a technical design (crate layout, the EPUB → layout → page pipeline on Rune, storage, and the first vertical slice: tap an EPUB in My Files → read it paginated with the default typography).
