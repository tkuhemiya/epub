# Android EPUB reader: product and technical landscape, and whether Rune can build it

*Researched 2026-12-21. Rune facts come from reading the repository with `gh api` on that date. The session ran out of web searches partway through, so these points rest on fewer or no fetched sources: Kobo, Apple Books, BookFusion, Kindle typography, Chromium MathML, and the Android brightness and keep-screen-on API pages. Where a claim comes from my own knowledge rather than a fetched source, it is marked "(not fetched)".*

Evidence ratings: **S** strong (meta-analysis, RCT or standard), **M** moderate (single controlled study), **W** weak (small sample, vendor data, forums), **Myth** (popular belief the evidence contradicts).

---

## 1. Standards a serious reader must handle

| Area | What it requires | Source | Rating |
|---|---|---|---|
| Core spec | EPUB 3.3 and **EPUB Reading Systems 3.3** became W3C Recommendations on 25 May 2023. Reading Systems 3.3 sets the conformance rules for reading apps. | W3C press release 2023, https://www.w3.org/press-releases/2023/epub33-rec/ ; https://www.w3.org/publishing/epub3/ | S |
| Accessibility | EPUB Accessibility 1.1 requires a `dcterms:conformsTo` claim in a fixed pattern (EPUB Accessibility version plus WCAG version and level, e.g. WCAG 2.2 AA). The reader should **surface this metadata** in the library. | W3C, https://w3c.github.io/epub-specs/epub33/a11y/index.html ; Techniques 1.1 https://www.w3.org/TR/epub-a11y-tech-11/ | S |
| Reflowable vs fixed layout | Readium CSS is for reflowable books only. Its docs say it "should not be used for fixed-layout EPUB". User settings are CSS variables on `:root`, with precedence USER > PUBLISHER > reading system. For FXL the Kotlin toolkit offers `spread` (auto/never/always), not typography settings. | Readium CSS docs https://readium.org/css/docs/ ; Kotlin preferences guide https://readium.org/kotlin-toolkit/3.1.2/guides/navigator/preferences/ | S (spec docs) |
| Pagination | Readium paginates reflowable content with CSS multi-column. Its design notes call `overflow: paged-x` faster but immature. | https://readium.org/technical/r2-navigator-design-dilemmas/ | M |
| Manifest | The Readium Web Publication Manifest (`application/webpub+json`) needs only a title and a reading order. Its EPUB profile requires XHTML resources. It is a good normalized model whatever renderer you use. | https://readium.org/webpub-manifest/ | S |
| Toolkit | Readium Kotlin toolkit 3.x has a streamer (EPUB 2 and 3), `EpubNavigatorFragment` (a WebView), PDF and audiobook support, an LCP module, and a BSD-3 license. | https://github.com/readium/kotlin-toolkit ; https://readium.org/kotlin-toolkit/3.3.0/guides/navigator/navigator/ | S |
| DRM | Readium LCP requires EDRLab membership and certification. Adopters include Bokusgruppen and EBSCO. You need it only for library or retail lending. | https://www.edrlab.org/readium-lcp/certified-apps-servers/ | M |
| Hyphenation | Chromium supports `hyphens: auto` on Android using AOSP dictionaries, limited to the locales those dictionaries cover. WebView bugs were reported in 2018. | https://issues.chromium.org/issues/41371243 ; blink-dev https://groups.google.com/a/chromium.org/g/blink-dev/c/sIRXYKA4jGE/m/44YfDTNkAwAJ | M |

Features you inherit from a browser engine (not fetched this session): MathML Core (Chromium 109+), inline SVG, `writing-mode: vertical-rl` with ruby for CJK, `dir=rtl` and bidi, `epub:type="noteref"`/`footnote` popups (the reader implements the popup; Readium exposes the hooks), `page-list` nav for print-page mapping, and SMIL Media Overlays (Readium has TTS and partial Media Overlays support). A custom renderer has to rebuild every one of these.

## 2. Competitor landscape (user sentiment; all **W** unless noted)

- **KOReader** (crengine, its own renderer, not a browser engine): it keeps adding CSS, recently `::first-letter`, `::first-line` and logical `float`. The maintainer says `position`, `overflow` and `clip` are unsupported with no plans to add them, there is no JavaScript, and fixed layout is not merged. https://github.com/koreader/koreader/pull/15155 ; https://www.mobileread.com/forums/showthread.php?t=335863. **This is the closest precedent for "custom renderer": after 15+ years it is still a subset engine.** Power users still prize its typography (hyphenation dictionaries, Knuth-Plass-like justification), its progress-sync server and OPDS.
- **Moon+ Reader Pro**: praised for very deep customization, key and gesture mapping, dictionaries and TTS. Recurring complaints are sync that covers bookmarks and position but not book files, sync loops, offline licence-check loops, a laggy shelf with large libraries, and ads in the free tier. https://www.similarplay.com/reviews/moon__reader_pro/apps/com.flyersoft.moonreaderp/page66
- **ReadEra**: the default free pick (no ads, no account, calm UI). Sync is local only and customization is "solid, not deep". **Librera**: open source with many formats, but busier UI. https://lecternreader.app/blog/best-epub-reader-android ; https://alternativeto.net/software/moon-reader/
- **Lithium**: still maintained (0.25.x). It shows that minimalism plus good defaults wins its own audience. https://www.mobileread.com/forums/showthread.php?p=4591803
- **Readest**: AGPL, Tauri v2 with Next.js, renders with foliate-js (a WebView), syncs files, progress and notes, with KOReader sync. **A current proof that a WebView-content app can be well regarded.** https://github.com/readest/readest
- **Kindle**: has volume-key paging, but the setting is buried. Enhanced typesetting (KFX) is store-only. https://www.amazonforum.com/s/question/0D54P000088TOI2SAO/android-volume-buttons-for-page-turn
- **Google Play Books**: 2,000-book upload limit, and a history of rejecting valid EPUBs. https://en.wikipedia.org/wiki/Google_Play_Books ; https://www.goodreads.com/author_blog_posts/14774174-google-play-books-and-my-epubs
- **Apple Books, Kobo, BookFusion**: not verified this session (no search budget left). From general knowledge, they are known for good default typography (Apple), Pocket and store integration (Kobo), and highlight export to Obsidian and Notion (BookFusion). Treat these as hypotheses.

**What power users consistently want:** per-book typography (font, size, margins, leading, justification with real hyphenation), configurable tap zones and volume keys, reliable cross-device position sync that is open (KOReader sync protocol), OPDS and Calibre integration, and highlight export to Markdown or JSON. **What they complain about:** proprietary sync that breaks, licence or DRM friction, ads, slow large libraries, and publisher CSS overriding user settings. Readium's USER > PUBLISHER precedence answers that last complaint.

## 3. Android ergonomics

- **Edge-to-edge is enforced** on Android 15 for apps targeting SDK 35. Targeting Android 16 removes the opt-out, so insets must be handled. https://developer.android.com/develop/ui/views/layout/edge-to-edge (S, platform documentation). Immersive reading uses `WindowInsetsControllerCompat.hide(systemBars())` with `BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE` (not fetched).
- **Font scale**: Android 14 allows up to **200%** system font scale with a nonlinear curve, so `scaledDensity` is no longer reliable. https://developer.android.com/about/versions/14/features (S)
- **Keep the screen on** with `FLAG_KEEP_SCREEN_ON` on the reading window, not a `WakeLock`. Set in-app brightness with `WindowManager.LayoutParams.screenBrightness` (0..1, or -1 to follow the system). Both are standard platform APIs (not fetched).
- **Refresh rate cost**: a 2026 arXiv measurement on a Snapdragon 8 Gen 2 phone found 30→120 Hz adds 10.8% energy on average and up to 16.3% for YouTube. https://arxiv.org/html/2604.25587 (M, preprint). An older Galaxy S20 report measured 472 mW at 60 Hz vs 656 mW at 120 Hz. https://www.sammobile.com/news/galaxy-s20-120hz-screen-refresh-rate-taxing-battery-life/ (W). Android 15 defaults games to 60 Hz for power. https://developer.android.com/games/optimize/display-refresh-rate-change (S)
- **OLED black**: Dash & Hu (2021, ACM MobiSys) found dark mode saves only **3–9%** at 30–50% brightness, but about 39–47% at 100%. Lowering brightness in light mode can match dark mode at higher brightness. https://dl.acm.org/doi/10.1145/3458864.3467682 (S for the power claim). **The common belief that dark mode saves lots of battery holds only at high brightness.**
- **PWM flicker**: IEEE 1789-2015 defines low-risk flicker regions, written for LED lighting. Its link to phone OLED dimming is plausible but not established. https://www.energy.gov/sites/default/files/2022-11/ssl-miller-lehman_flicker_lightfair2015.pdf (W for displays). A design idea follows from this but has not been tested: dim with an in-app overlay instead of dropping panel brightness below the device's PWM threshold.

## 4. Eye-strain and reading evidence (drives the requirements)

| Claim | Evidence | Rating |
|---|---|---|
| Dark text on light (positive polarity) gives better acuity and proofreading for both young and old readers. The likely mechanism is higher luminance, which shrinks the pupil. | Piepenbrock, Mayr, Mund & Buchner 2013, *Ergonomics* 56(7) https://www.researchgate.net/publication/236662424 ; the benefit is largest at small sizes: Piepenbrock et al. 2014, *Human Factors* https://journals.sagepub.com/doi/abs/10.1177/0018720813515509 | M–S |
| "Dark mode reduces eye strain" | Results are mixed and depend on ambient light. Benefits show up mainly in bright surroundings, and some studies find no difference in dim light. https://pmc.ncbi.nlm.nih.gov/articles/PMC12027292/ | **Popular belief overstated (W/mixed)** |
| Blue-light filters reduce eye strain | RCT with n=120 found no effect on symptoms or critical flicker fusion: Singh, Downie & Anderson 2021, *Am J Ophthalmol* 226:243 https://www.semanticscholar.org/paper/bea9b439fb2325fd729c89d33a58e343fb9d4b64 . Cochrane review of 17 RCTs: "probably make no difference": Singh et al. 2023, CD013244 https://pubmed.ncbi.nlm.nih.gov/37593770/ | **Myth (S)** |
| Night-tint modes protect sleep | Bright iPad reading for 4 h before bed delayed melatonin and sleep: Chang et al. 2015, *PNAS* https://www.pnas.org/doi/10.1073/pnas.1418490112 (S for light exposure). But iPhone Night Shift gave no sleep benefit (n=167): Duraccio et al. 2021, *Sleep Health* https://gwern.net/doc/zeo/2021-duraccio.pdf | Tint alone: **weak/myth**; low total luminance is what matters |
| The 20-20-20 rule | Reminders reduced symptoms but not clinical signs, and the effect faded a week after stopping: Talens-Estarelles et al. 2023, *Contact Lens & Anterior Eye* 46:101744 https://research.aston.ac.uk/en/publications/the-effects-of-breaks-on-digital-eye-strain-dry-eye-and-binocular/ | M |
| Screens suppress blinking | All reading lowers blink rate, and only electronic reading raised incomplete blinks: Argilés et al. 2015, *IOVS* 56(11) https://pubmed.ncbi.nlm.nih.gov/26517404/ . Digital eye strain prevalence is 50%+: Sheppard & Wolffsohn 2018, *BMJ Open Ophthalmol* https://research.aston.ac.uk/en/publications/digital-eye-strain-prevalence-measurement-and-amelioration/ | M |
| LCD is more fatiguing than e-ink or paper | Benedetto et al. 2013, *PLoS ONE* (n=12) https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0083676 vs no extra EEG or eye-tracking effort on tablet: Kretzschmar et al. 2013, *PLoS ONE* https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0056178 | W/contested. Subjective preference does not match objective effort |
| Print size | Fluent reading spans x-height about 0.2°–2°. Below the critical print size, reading slows. Legge & Bigelow 2011, *J Vision* 11(5) https://graphicdesign-research.com/images/LeggeBiglow-2011.pdf | S |
| Line length | Readers prefer about 45–72 characters per line. Speed can peak at longer lines (~100 cpl). Dyson 2004, *Behaviour & IT* 23:377 https://stu.westga.edu/~ssynan1/literacy/Dyson.pdf | M |
| Scrolling vs paging | Scrolling hurt comprehension of complex text, most for readers with low working memory: Sanchez & Wiley 2009, *Human Factors* 51(5) https://pdfs.semanticscholar.org/ba26/667db7363b18acfcfa75f086caf355826cf0.pdf . Paper beats screen slightly, and the gap is growing (g = −0.21, n = 171k): Delgado et al. 2018, *Educ Res Rev* 25:23 https://www.uv.es/lasalgon/papers/Delgado%202018%20dont%20throw%20away%20your%20printed%20books.pdf | M / S |
| Serif vs sans | No meaningful legibility difference: Arditi & Cho 2005, *Vision Research* 45 https://www.researchgate.net/publication/7661546 | **Myth (M)** that serifs matter |
| Dyslexia fonts | Dyslexie font gave no benefit (n=170+): Kuster et al. 2018, *Annals of Dyslexia* https://www.ncbi.nlm.nih.gov/pmc/articles/PMC5934461/ . **Letter spacing** does help: Zorzi et al. 2012, *PNAS* https://www.pnas.org/doi/10.1073/pnas.1212877109 | Font: **myth**. Spacing: M |

## 5. Can Rune do this?

**What Rune has** (from repo files):
- Pre-release, created 2026-10-22, about 13.4k stars. Pin a `dev` rev. ("Rune is pre-release. Pin a rev of `dev`", README.md)
- Android runs through a Kotlin `RuneActivity`/`RuneView` (SurfaceView plus Choreographer) and JNI, with Vulkan and GLES via wgpu.
- Edge-to-edge, IME through a custom `InputConnection`, native selection handles with an `ActionMode` toolbar and `Magnifier`, and TalkBack via an `AccessibilityNodeProvider` (AccessKit).
- It keeps its runtime alive across `fontScale` and rotation changes, and votes the panel's highest refresh rate when above 60 Hz via `Surface.setFrameRate`, clearing the vote on pause. (ANDROID.md)
- Frames are drawn on demand, so a static page should cost nothing between interactions.
- Text: its own `rune-text` engine with HarfRust shaping, UAX#14 line breaking, a bidi implementation, and multi-column partitioning.
- `rune-justify` does Knuth-Plass total-fit breaking, but its source says: "*Not yet ported: dictionary hyphenation, breaks after a source hyphen*" (crates/rune-justify/src/lib.rs).
- Layout supports Flexbox, Grid and Block, and there is an SVG crate.
- Math is KaTeX/RaTeX for Markdown, **not MathML**.

**What it lacks for EPUB:**
- No HTML/CSS cascade engine for arbitrary publisher CSS. `rune-edit/html` is rich-text editing, not a browser engine.
- No `writing-mode` or ruby; code search finds `writing-mode` only in layout geometry and the web observer.
- No hyphenation dictionaries, no MathML, no FXL, no Media Overlays, no JavaScript.
- No brightness, keep-screen-on or volume-key APIs in ANDROID.md. Media keys are mapped but volume keys are not. You would add these in your own Kotlin through `rune.toml` `[android] sources`.
- **Embedding a WebView inside Rune layout has no Android backend.** `El::native_view` supports only macOS, iOS and Windows (plus web and Linux paths), and Android falls through to the stub (ELECTRON.md, `native_view/mod.rs` cfgs). Mixing Rune with a WebView on Android means sibling Android Views in your own Activity: a SurfaceView with z-ordering issues, two input systems and two accessibility trees.

**anomaly-rune-ui** describes itself as "Alpha, internal… never published to crates.io". Its components are for desktop utilities: a ⌘K palette, keycaps, permission rows. Little of it applies to a mobile reader.

**Risks of a custom GPU renderer for EPUB:** KOReader is the evidence here. A purpose-built engine still lacks positioning and FXL after years of work. You would also re-implement the CJK, RTL, MathML, SVG-in-HTML, footnote and accessibility semantics that Chromium already ships. And for TalkBack users you would have to build a semantic tree for book text yourself, where a WebView provides it.

### Architecture options

| Option | Spec coverage | Typography control | Effort and risk | Verdict |
|---|---|---|---|---|
| **A. Kotlin/Compose + Readium Kotlin (WebView content)** | Highest: EPUB 2/3, FXL, MathML, CJK, RTL, LCP and TTS through Chromium and Readium | Good via Readium CSS; hyphenation depends on AOSP dictionaries | Lowest; mature and BSD-3 | **Recommended baseline** |
| **B. Hybrid: Kotlin host Activity with the Readium navigator for content, Rune for library, settings and annotation UI** | Same as A | Same as A | Medium: two toolkits, a SurfaceView next to a WebView, and Rune's API churn | Choose only if cross-platform Rune chrome is a strategic goal |
| **C. All-Rune custom renderer** (Readium manifest parsing in Rust plus your own CSS subset on rune-layout and rune-text) | Low: reflowable Latin, RTL and maybe CJK horizontal; no FXL, MathML or vertical text for years | Potentially best-in-class (Knuth-Plass, GPU text) once hyphenation is ported | Very high; repeats KOReader's path | Only as a later "fast path" for simple reflowable books, falling back to WebView, and that fallback needs a native-view backend Rune lacks on Android |

**Recommendation:** build option **A** now. If Rune matters, prototype **B** with RuneView only on non-reading screens. Track two triggers in Rune for revisiting C: an Android `native_view` backend and a ported hyphenation dictionary. Use RWPM as the internal publication model so the renderer can be swapped later.

---

## 6. Testable product requirements (long sessions, low eye strain)

1. **Paged mode by default**, with scroll mode as an option (Sanchez & Wiley 2009). Test: a fresh install opens books paged.
2. **Default body x-height ≥ 0.3°** at an assumed 35 cm distance, which is about 1.8 mm and 1.5× the 0.2° critical print size. Adjustable from 0.2° to 2° (Legge & Bigelow 2011). Test: measure on 3 device densities.
3. **Default line length 45–75 characters per line**, user-adjustable up to 100. Enforced by max-width in both orientations (Dyson 2004).
4. **Body-text contrast ≥ 7:1 in every built-in theme** (WCAG 2.2 AAA 1.4.6, https://www.w3.org/TR/WCAG22/ ; not fetched). Light theme is the default in bright ambient light, with an option to follow the system (Piepenbrock 2013).
5. **Text spacing controls** must cover at least WCAG 1.4.12 values: line height 1.5×, paragraph spacing 2×, letter spacing 0.12 em, word spacing 0.16 em, with no clipping or overlap. Offer letter spacing as the dyslexia aid (Zorzi 2012), not a special font.
6. **User settings override publisher CSS** (Readium USER > PUBLISHER precedence). Test: a book with `!important` font-size still obeys the user's size.
7. **Hyphenation plus justification** for the top 20 locales, with ragged-right as the default fallback where no dictionary exists.
8. **Respect system font scale up to 200%** without clipped UI (Android 14 guidance).
9. **Zero idle redraws:** 0 frames rendered while a page is static (check with `dumpsys SurfaceFlinger`/gfxinfo). Request a high refresh rate only during animations or flings, and offer a "60 Hz reading" toggle. Target ≥10% display-energy saving compared with always-120 Hz (arXiv 2026).
10. **Pure-black OLED theme** available, described honestly as a battery saver at high brightness (Dash & Hu 2021), not as an eye-health feature.
11. **No eye-strain claims for warm or blue-light filters** (Cochrane 2023). Bedtime mode lowers total luminance (warm tint is optional), which is the factor Chang 2015 implicates.
12. **In-app brightness** through `screenBrightness`, plus an overlay dimmer that goes below the system minimum. Swipe on the edge to adjust. Hypothesis to verify with a photodiode: the overlay avoids low-frequency PWM.
13. **Keep-screen-on** with `FLAG_KEEP_SCREEN_ON`, released after a user-set idle time (default 10 min with no page turn). No wake locks. Test: the screen sleeps after the idle time.
14. **Optional break reminder** (20-20-20 style), off by default and clearly labelled as relief for symptoms (Talens-Estarelles 2023).
15. **Input:** volume-key paging (with an inverse option), configurable tap zones and swipes, and page-turn input-to-photon latency ≤ 50 ms at p95.
16. **Accessibility:** TalkBack reads continuous text across page boundaries, page turns are exposed as accessibility actions, and EPUB Accessibility 1.1 metadata appears on book details.
17. **Interop:** OPDS 1.2 and 2.0 catalogs, Calibre content server, KOReader-sync-compatible progress sync, and highlight export to Markdown and JSON with CFI locators.
18. **Spec coverage** passes the W3C EPUB 3 reading-system test suite for footnote popups (`epub:type` noteref), page-list navigation, RTL, vertical CJK, MathML and FXL spreads.