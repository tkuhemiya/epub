I covered every topic you listed. A few points are thinner than the rest, and I flag them inline: older-reader font weight, high-DPI rendering, paragraph indent versus spacing, and mobile line length. A few full texts (ACM, Springer, PMC) were paywalled or blocked bot fetches. For those, the numbers come from the abstract, a repository record or a publisher summary, and the text says so. The Bababekova citation was not checked in this session; I added it for the viewing-distance arithmetic. Everything else was checked against a fetched page or search results. I wrote no files.

---

# Screen typography for reading: what the evidence supports

**Evidence ratings:** **Strong** = replicated, large samples or a meta-analysis. **Moderate** = one or more decent controlled studies that broadly agree. **Weak** = small, single, or desktop-era studies, or results that conflict. **Myth** = a popular belief that the evidence contradicts.

## 1. Font size and x-height

- **Critical print size (CPS).** Reading speed rises with text size up to a critical size, then levels off over a wide plateau. Below that size, speed drops sharply. For normally sighted adults the CPS is about **0.2° of x-height**; one RSVP study found 0.14 to 0.2°. **Strong.** Source: Legge & Bigelow 2011, *Journal of Vision* 11(5) — https://pdfs.semanticscholar.org/7355/3f7ded4c11a6ce4f578c73427201a544e63f.pdf
- **x-height sets apparent size, not point size.** Two fonts at the same point size can differ a lot in how big they look. Beier's legibility work says x-height defines perceived size. **Moderate.** Sources: https://typ.dk/wp-content/uploads/2023/07/2016Digital_Fonts-CH5_Beier.pdf ; Wallace et al. 2022 (below) had to normalize fonts by perceived size, because unnormalized size skewed preference.
- **Bigger than the old "12 pt" advice.** An eye-tracking study of 104 participants reading Wikipedia tested Arial at 10 to 26 pt. Readability (mean fixation duration) improved as size increased. Comprehension was significantly better at 18 and 26 pt. The authors recommend at least 18 pt for text-heavy sites. Earlier studies that recommended 12 pt never tested anything above 14 pt. **Moderate.** Source: Rello, Pielot & Marcos 2016, CHI — https://pielot.org/pubs/Rello2016-Fontsize.pdf
- **Older readers.** In a study of older adults, 14 pt was more legible than 12 pt, and participants preferred the larger size. **Moderate.** Source: Bernard, Liao & Mills 2001, CHI EA — https://www.researchgate.net/publication/228981600 . Older readers are hurt more by poor text design: Dobres et al. 2016, *Ergonomics* 59(10) — https://www.researchgate.net/publication/289489830
- **Mobile.** When readers can choose their own viewing distance, character size matters less, because they move the phone. **Weak** (Chinese script). Source: Huang 2019 — https://www.researchgate.net/publication/330051180 . The common habit of holding a phone at about 32 to 36 cm (Bababekova et al. 2011, *Optometry & Vision Science*, https://doi.org/10.1097/OPX.0b013e3182279cfa) means 0.2° works out to about **1.2 mm of x-height**. Typical 16 to 18 sp ebook defaults sit only a little above the CPS, so there is not much acuity reserve.

## 2. Line length (characters per line, cpl)

- **Dyson's review.** Characters per line is the variable that matters, not physical width. Studies converge on roughly **55 cpl** for screen reading. **Moderate.** Source: Dyson 2004, *Behaviour & Information Technology* 23(6) — https://www.tandfonline.com/doi/abs/10.1080/01449290410001715714 (PDF: http://www.eldritch.org/erskin/temp/layout_on_screen.pdf)
- **Dyson & Haselgrove 2001.** At 55 cpl, comprehension was better than at 100 cpl, at both normal and fast reading speeds. Published in *IJHCS* 54(4) — https://www.semanticscholar.org/paper/602a53a86c84dcdf8b5024c3a2abd2950389b55a
- **Nanavati & Bias 2005.** This literature review recommends staying at or below about 70 cpl. Very short and very long lines both disrupt eye movements. Published in *Visible Language* 39(2) — https://journals.uc.edu/index.php/vl/article/view/5765
- **Conflicting speed data.** In Shaikh 2005 (n=20), **95 cpl** was read fastest, with no effect on comprehension. Readers still split their preference between the extremes. Source: https://www.researchgate.net/publication/253615156 . In Ling & van Schaik 2006, *IJHCS* 64(5), which tested 55 to 100 cpl on visual search, longer lines favoured scanning. **Weak/conflicting.** Source: https://www.semanticscholar.org/paper/c676565813cd45ca385d0da2cc9db50b73b6930d
- **Popular belief versus evidence.** The 45 to 75 cpl band from Bringhurst is a sensible comfort range. But "long lines slow you down" is **not well supported** for skilled screen readers; long lines sometimes win on raw speed. Shorter lines tend to be preferred and may help comprehension and struggling readers. Mobile portrait screens usually give 30 to 45 cpl at comfortable sizes. **No controlled study tests mobile line length directly**; the mobile figures in circulation come from practitioner guides.

## 3. Line spacing (leading)

- **Foveal vision.** Reading speed improves as lines move apart, but the gains level off near **1.25× standard spacing**. Peripheral vision keeps benefiting up to 2×, because extra space reduces crowding between lines. **Moderate.** Source: Chung 2004, *Optometry & Vision Science* 81(7) — https://www.researchgate.net/publication/8457808
- **Both extremes hurt.** Line spacing of **0.8 and 1.8 impaired** readability and comprehension. The effects were smaller than the font-size effects. **Moderate/weak.** Source: Rello et al. 2016 (above).
- **Little effect on performance.** In a comparison of four white-space layouts, leading did not change performance, though it did shape preference. **Weak.** Source: Chaparro et al. 2004, *Usability News* — https://soar.wichita.edu/server/api/core/bitstreams/90254df5-57a5-4d17-ac4c-d7309ffb1b4e/content
- **Standard.** WCAG 2.1 SC 1.4.12 requires that content still works when users set line height to 1.5, paragraph spacing to 2×, letter spacing to 0.12em and word spacing to 0.16em. This is a *robustness* requirement, not a proven optimum. Source: https://www.w3.org/WAI/WCAG21/Understanding/text-spacing.html

## 4. Letter and word spacing

- **Zorzi et al. 2012** (*PNAS* 109:11455; 54 Italian and 40 French dyslexic children aged 8 to 14). Extra-large letter spacing roughly **doubled accuracy** and made reading about **20% faster**. Typical readers did not benefit. Source: https://www.pnas.org/doi/10.1073/pnas.1205566109 . The paper drew a critique on whether the effect is practically significant: https://www.pnas.org/doi/10.1073/pnas.1212877109
- **Galliussi et al. 2020** (*Annals of Dyslexia* 70:141). Wider letter spacing **without matching wider word spacing slowed reading**, and typical readers were the ones clearly slowed. Dyslexic children read faster with increased word spacing in one condition. Source: https://link.springer.com/article/10.1007/s11881-020-00194-x
- **Wallace, Dobres, Bylinskii & Sawyer 2022** (*Journal of Vision* 22(14):3349, abstract; n=215 adults). Character spacing affected speed more than word spacing. The extremes (−0.1em and +0.4em letter spacing; −0.2em and +1.5em word spacing) lowered speed, comprehension and preference. Fast readers were hurt most by wide spacing (r = −0.38). Source: https://readabilitymatters.org/articles/space-for-readability
- **Ratings.** Spacing gives a modest benefit for some dyslexic children: **moderate**, and only when word spacing scales with letter spacing. For typical adults, default spacing is near optimal and large changes hurt: **moderate**. A 2026 meta-analysis of dyslexia fonts (below) reports that letter spacing had no effect on speed, accuracy or comprehension. That point comes from a secondary summary, so treat the spacing benefit as uncertain.

## 5. Serif vs sans-serif

- **Serifs alone make no difference.** Faces that differed only in having serifs showed no legibility difference. **Strong** (well-controlled). Source: Arditi & Cho 2005, *Vision Research* 45 — https://www.researchgate.net/publication/7661546
- **Stroke contrast matters more than serifs.** Low-contrast sans-serifs performed best. Among serif faces, high contrast beat low contrast. **Moderate.** Source: Minakata & Beier 2022, *Acta Psychologica* 228:103623 — https://typ.dk/wp-content/uploads/2023/07/2022MinakataBeierStrokeSerifNormalVision.pdf
- **Myth:** "Serifs for print, sans for screen" and "serifs guide the eye." Neither holds up. On modern high-DPI screens, any well-made text face works, and familiarity and individual fit matter more (section 7).

## 6. Dyslexia fonts

- **Wery & Diliberto 2017** (*Annals of Dyslexia* 67:114; n≈12). OpenDyslexic did not improve reading rate or accuracy, and **no participant preferred it**. Source: https://eric.ed.gov/?id=EJ1156546
- **Kuster et al. 2018** (*Annals of Dyslexia* 68:25; n=170 dyslexic children). Dyslexie gave no speed or accuracy gain over Arial, for children with or without dyslexia. Source: https://link.springer.com/article/10.1007/s11881-017-0154-6
- **Rello & Baeza-Yates 2013** (ASSETS; n=48, eye-tracking). Sans-serif, monospaced and roman faces were good. Italics hurt. OpenDyslexic gave no benefit. Source: https://www.changedyslexia.org/publications/pdfs/2013-ASSETS-Good%20Fonts%20for%20Dyslexia.pdf
- **Azzarello et al. (*Annals of Dyslexia*, 2026 online first)**: a meta-analysis of 15 studies with N=688. Overall effect **g = −0.04**, 95% CI [−0.15, 0.07]. Source: https://link.springer.com/article/10.1007/s11881-026-00389-8 ; https://strathprints.strath.ac.uk/97732/
- **Rating: myth** that dyslexia fonts improve reading performance. Offer them anyway for preference and a sense of comfort, but do not claim a benefit.

## 7. Individuated fonts (Adobe / Readability Consortium)

- **Wallace, Bylinskii et al. 2022**, *ACM TOCHI* 29(4). Hundreds of crowdworkers read in **16 fonts normalized by perceived size**. Comparing each person's fastest and slowest font, reading speed differed by **35%**, with no loss of comprehension. **Preference did not predict speed**, and no single font was best for everyone. Sources: https://dl.acm.org/doi/10.1145/3502222 ; preprint: https://shaunwallace.org/files/Readability__TOCHI.pdf
- **Wallace et al. 2020**, CHI EA (late-breaking work). Readers' favourite font was rarely their fastest. Source: https://dl.acm.org/doi/10.1145/3334480.3382985
- **Cai et al. 2022**, DIS (n=252, ages 18 to 71). FontMART, a learning-to-rank model, picks a font per reader. Its top pick gave **14 to 25 WPM** over default fonts and about 23 WPM over a random font, without hurting comprehension. Press coverage says age was the strongest predictor of the recommended font. Sources: https://jeffhuang.com/papers/PersonalizedFont_DIS22.pdf ; https://readabilitymatters.org/articles/personalized-font-recommendations-with-machine-learning
- **Rating: moderate.** The caveats: these were short "interlude" passages read remotely, not long reading sessions. The 35% is a best-versus-worst comparison within each person, not an average gain over a good default.

## 8. Bionic Reading

- **Snell 2024**, *Acta Psychologica* 247:104304. Participants read 100 paragraphs; reading times showed **no significant difference** between Bionic and normal text. Source: https://research.vu.nl/en/publications/no-bionic-reading-does-not-work/
- **Readwise 2022** (n=2,074, uncontrolled online test). Readers were **2.6 WPM slower** with Bionic on. Source: https://blog.readwise.io/bionic-reading-results/
- **Beelders 2025**, *Journal of Eye Movement Research* 18(5):49. Bolding the start of words did not pull fixations there. Speed and comprehension showed no gain. Source: https://doi.org/10.3390/jemr18050049
- **Rating: myth.** It can be a novelty toggle at most, off by default.

## 9. Justification, hyphenation and rivers

- **Left alignment is as good or better.** For search on web pages, left-aligned text was as good as or better than justified, yet participants *preferred* justified. **Weak/moderate.** Source: Ling & van Schaik 2007, *Displays* — https://www.sciencedirect.com/science/article/abs/pii/S0141938207000133
- **Older studies conflict.** Some found justified text read about 10% slower; others failed to replicate that (summarised in Dyson 2004). Dyslexia guidance (British Dyslexia Association, Rello's studies) uses left alignment because justification produces uneven word spacing. **Weak.**
- **Rivers.** Justified text on narrow mobile columns, without hyphenation, produces large and variable word gaps. Galliussi 2020 shows that word spacing out of proportion to letter spacing matters, which makes this a plausible mechanism for harm. Readium CSS says hyphenation is "optional with left but critical with justify." Source: https://github.com/readium/css/blob/master/docs/CSS14-user_settings_recs.md
- **Popular belief versus evidence.** "Justified looks more professional" is about preference, not performance.

## 10. Margins, white space and paragraphs

- **Margins.** Text with margins was read more *slowly* but understood *better*, and readers preferred it. **Weak/moderate.** Source: Chaparro et al. 2004 (above).
- **Paragraph indent versus spacing.** No controlled prose study exists; Dyson 2004 notes the gap. Readium recommends treating them as a pair: indent **or** vertical space, not both. **No evidence; convention only.**

## 11. Font weight, rendering and polarity

- **Weight depends on rendering quality.** With poor rendering, the lightest weight became markedly less legible. With good rendering, lighter weights were slightly *more* legible than heavy ones. These were glance tasks. **Weak** for long-form reading. Source: Dobres, Reimer & Chahine 2016, AutoUI — https://jdobr.es/pdf/Dobres-etal-2016-Auto-UI.pdf
- **Subpixel rendering.** ClearType produced faster task performance, with large individual differences. Source: Dillon et al. 2006, CHI. A second study found ClearType did *not* improve legibility, speed or comfort over grayscale, though readers preferred moderate ClearType. Source: Sheedy et al. 2008, *Displays* 29(2) — https://www.researchgate.net/publication/223616195 . **Weak.** It matters little at ≥300 ppi, where grayscale anti-aliasing is enough. Hinting is mostly irrelevant at phone pixel densities.
- **Polarity.** Dark text on a light background gave better acuity and proofreading for both young and old adults. **Moderate.** Source: Piepenbrock et al. 2013, *Ergonomics* 56(7) — https://www.tandfonline.com/doi/abs/10.1080/00140139.2013.790485 . Dark mode is still a valid comfort option for dim rooms, but the performance claim goes against it.

## 12. Readium CSS defaults and Bringhurst

- **Readium CSS v2** dropped its 40rem line-length cap in favour of 100% width with user control. The Playground presets are **40 / 55 / 70 cpl** (min / optimal / max), and its auto-column logic uses an "optimal line-length computed for the current font." The release note itself calls the presets "for demonstration purposes" and gives no rationale for the numbers. Source: https://blog.readium.org/release-note-readium-css-v2/ . The heading type scale defaults to 1.2: https://readium.org/css/docs/CSS08-defaults.html . The user-settings recommendations are qualitative: normalize size across fonts (x-height), apply the user's spacing to body text, and enforce a "disable ligatures" choice: https://github.com/readium/css/blob/master/docs/CSS14-user_settings_recs.md
- **Bringhurst** (*The Elements of Typographic Style*) recommends 45 to 75 cpl, about 66 ideal; generous leading; justified text with hyphenation. The cpl range **agrees** with Dyson and Nanavati & Bias. Justification as a default **lacks performance evidence**. These are craft norms built for print and for looks, so treat them as sensible defaults, not proven optima.

---

## Product requirements: Android EPUB reader for long, low-strain sessions

1. **Size by x-height, not sp.** The default body x-height should be at least **1.4 mm on screen** (about 0.23° at 35 cm, just above the CPS; roughly 18 sp for a face whose x-height is half its em). Offer **at least 12 steps** up to **3× the default** or more. *Test:* measure x-height in px ÷ (densityDpi / 25.4) ≥ 1.4 mm at the default.
2. **Keep perceived size constant across fonts.** When the user switches font, scale so that x-height changes by **no more than ±5%** (Readium rec; Wallace 2022). *Test:* render the same paragraph in every bundled font and compare measured x-heights.
3. **Older-reader preset.** If the user picks a "large" or 60+ profile in onboarding, set the default x-height to **at least 2.0 mm** (about 0.33° at 35 cm, giving a 1.5× acuity reserve). This is an engineering margin built on Legge and on Bernard 2001's 14 pt result, not a measured optimum.
4. **Line length.** Target **45 to 70 cpl**, default about **60**, and never more than **75 cpl**. On tablets or landscape, switch to two columns when a single column would exceed 75. On phones, accept whatever the width gives (often 35 to 45) and **do not shrink the font** to reach a cpl target. *Test:* compute average cpl per page from the layout engine at every size step and orientation.
5. **Line height.** Default **1.4 to 1.5** (unitless). User range **1.2 to 2.0**, but warn at or below 1.0. Never default below 1.2 or above 1.8 (Rello 2016; Chung 2004; WCAG 1.4.12).
6. **Letter and word spacing controls.** Letter spacing from **0 to +0.12em** by default, with an extended accessibility range up to +0.35em. **Tie word spacing to letter spacing** (when the user adds letter spacing, add at least as much word spacing, in em). Block negative letter spacing below −0.05em. Layout must survive WCAG 1.4.12 values without clipping. *Test:* automated check that nothing overflows with the 1.4.12 values applied.
7. **Alignment.** Default **left / ragged-right on phones**. Justification is opt-in, and when on, **hyphenation must be on** (language-aware, minimum word length 6, at most 2 hyphenated lines in a row). *Test:* on justified pages, 95th-percentile inter-word gap ≤ 2× the nominal word space.
8. **Paragraph style.** A single control: **indent (1em to 1.5em, no extra space)** or **block (0.5 to 1 line of space, no indent)**. Do not apply both by default.
9. **Margins.** Side margins of at least **5% of width (≥16 dp)** on phones. Use generous outer margins on tablets rather than very long lines (Chaparro 2004).
10. **Font choice.** Bundle 6 to 8 high-quality text faces covering serif (low and high contrast), humanist sans and one familiar system face. Offer a **"find my fastest font" timed test**: about 3 short passages per font, measuring WPM plus a comprehension check (Wallace/Cai protocol). Never pick a font based only on stated preference. *Test:* the in-app speed test's results are stable when it is repeated.
11. **Dyslexia fonts.** Include OpenDyslexic as a preference option, but **make no claim of efficacy** in the UI (meta-analysis g ≈ 0). Recommend spacing and size controls instead.
12. **Bionic Reading.** Ship it off by default, or not at all. Do not market it as a speed feature.
13. **Weight and rendering.** Default to regular weight (about 400). Offer a weight slider of roughly 300 to 500 using variable fonts; recommend 450 to 500 on screens below 300 ppi and for low-contrast themes. Use grayscale anti-aliasing and no hinting on screens of 300 ppi or more. Respect "disable ligatures."
14. **Polarity and themes.** Default to a light background, with contrast of at least **7:1** (WCAG AAA) for body text. Offer sepia and dark themes. In dark mode use off-white on near-black, contrast 7:1 to 15:1, to avoid halation. These dark-mode values are a convention, not tested.
15. **User control stays.** Every default above can be overridden per book and saved. EPUB `max-width` and paragraph styles set by the author are respected unless the user overrides them (Readium cascade).

The gaps where the app should prefer user control over hard-coded values: no controlled studies of long-session eye strain, no direct test of mobile line length, no prose test of paragraph indent versus spacing, and little modern high-DPI rendering research.