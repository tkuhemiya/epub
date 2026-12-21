# Digital long-form reading: what the evidence says, and requirements for an Android EPUB reader

**How this was sourced.** Most claims below come from abstracts, publisher pages and citing papers. I read three sources in full: Delgado et al. 2018 (PDF), Mangen et al. 2019, and Delgado & Salmerón 2021. The session's web-search limit ran out partway through, so a few items were not checked and are marked **[unverified]**. The "Mangen 2014" study you named is probably Mangen & Kuiken 2014 ("Lost in an iPad"). I could not retrieve it, so this report uses Mangen, Olivier & Velay 2019 instead, which is the Kindle-vs-paper plot-sequence study.

**Rating scale.** Strong means meta-analyses or several replications. Moderate means a few good experiments. Weak means single, small or indirect studies. Myth means the evidence contradicts the claim.

---

## 1. Screen vs paper comprehension

| Finding | Evidence | Rating |
|---|---|---|
| Paper beats screens for comprehension, but the effect is small: g = −0.21 across 54 studies and 171,055 participants. | Delgado, Vargas, Ackerman & Salmerón 2018, *Educational Research Review* 25:23–38. https://doi.org/10.1016/j.edurev.2018.09.003 | Strong |
| The paper advantage grows under time pressure. It holds for informational texts but **not for narrative-only texts**. It **grew larger from 2000 to 2017**, so it is not fading as people get used to screens. | Same paper | Strong |
| Device type (computer vs handheld) and the need to scroll did not reach significance as moderators. Even so, the effect was numerically larger when scrolling was required. | Same paper (Table 1) | Moderate |
| g = −0.25 across 33 studies. The deficit is limited to expository text, with no difference for narrative. Reading time did not differ. Readers judged their own performance more accurately on paper (g = 0.20). | Clinton 2019, *J. Research in Reading* 42:288–325. https://doi.org/10.1111/1467-9817.12269 | Strong |
| g = −0.21 over k = 56 effects. Significant on computers (−0.23) but not on handheld devices (−0.12, p = .11). No difference in reading speed. | Kong, Seo & Zhai 2018, *Computers & Education* 123:138–149. https://doi.org/10.1016/j.compedu.2018.05.005 | Strong |
| On handheld devices the screen penalty is about **half** the earlier estimates (g ≈ −0.10 to −0.11, from 38 between-subject and 21 within-subject studies). It is larger for undergraduates. | Salmerón et al. 2024, *J. Educational Psychology* 116(2):153–172. https://doi.org/10.1037/edu0000830 | Strong |
| The problem is metacognitive. With fixed study time, screen and paper scores were equal. When readers set their own time, screen readers were overconfident and divided their time erratically. | Ackerman & Goldsmith 2011, *JEP: Applied* 17:18–32. https://doi.org/10.1037/a0022086 | Moderate |
| Readers' preferences do not match measured effort. On EEG and eye-tracking, older adults read a backlit tablet with *less* effort than paper, yet everyone said they preferred paper. | Kretzschmar et al. 2013, *PLoS ONE* 8:e56178. https://doi.org/10.1371/journal.pone.0056178 | Moderate |

**Where popular belief is wrong:**
- **"Screens rot comprehension."** The real effect is small. It applies mainly to expository text read under time pressure, and it is close to zero for narrative fiction on handhelds.
- **"Younger digital natives will close the gap."** The opposite happened: the gap widened over the 2000–2017 period.

### The shallowing hypothesis
The idea traces to Carr's *The Shallows* (2010) and was tested by Annisette & Lafreniere 2017, *Personality and Individual Differences* 115:154–158 (https://doi.org/10.1016/j.paid.2016.02.043). It proposes that habitual quick, fragmented use of screens trains readers into shallow processing.

The most direct test is Delgado & Salmerón 2021, *Learning and Instruction* 71:101396 (https://pmc.ncbi.nlm.nih.gov/articles/PMC7463273/). Readers had 132 participants and a 3,010-word expository text:
- Under time pressure, print readers cut mind-wandering from .22 to .15. Screen readers stayed at .22.
- Screen readers under pressure scored 50% on comprehension, against 64–68% in the other three conditions.
- The effect was small (ηp² = .04), and controlling for mind-wandering only partly explained it.

A related correlational meta-analysis, Altamura, Vargas & Salmerón 2023, *Review of Educational Research* (https://www.uv.es/lasalgon/papers/2025_did_screens_stole.pdf), found that leisure digital reading pays off less for comprehension than print reading does.

**Rating: moderate as a mechanism, weak as a causal account of what heavy screen use does to people over the long term.**

---

## 2. Pagination vs scrolling, spatial memory, page-turn animation

- **Sanchez & Wiley 2009**, *Human Factors* 51(5):730–738 (https://doi.org/10.1177/0018720809352788). Scrolling reduced understanding of complex texts, mainly for readers with low working-memory capacity. *Moderate* (desktop, 2009).
- **Wästlund, Norlander & Archer 2008**, *Computers in Human Behavior* 24(3):1229–1245 (https://www.researchgate.net/publication/223847121). Paging lowered mental workload in a dual-task setup. Accounts of its comprehension result conflict. *Moderate*.
- **Joshi, Casiez & Vogel 2025**, CHI EA (https://dl.acm.org/doi/10.1145/3706599.3720178). On smartphones there was **no difference** in comprehension, reading time or workload between paging and scrolling. Pagination was marginally better on comprehension. The authors recommend letting users switch modes. *Moderate*.
- **Mangen, Olivier & Velay 2019**, *Frontiers in Psychology* (https://doi.org/10.3389/fpsyg.2019.00038). 50 adults read a 28-page story (about 10,800 words, about one hour).
  - No differences in overall recall, engagement or reading time.
  - Print readers did better at reconstructing the plot order (Kendall distance 4.8 vs 7.8, p < .05) and on time and sequence questions (57% vs 44%).
  - Readers who knew *where* events sat in the text also ordered them better (r = −.36).
  - Caveats: page numbers and the progress bar were hidden, and most participants were new to Kindles.
  - *Moderate for the narrow claim, weak for generalising.*
- **Hou, Rashid & Lee 2017**, *Computers in Human Behavior* 67:84–94 (https://doi.org/10.1016/j.chb.2016.10.014). The screen deficit tracked how well readers could form a cognitive map of the text, not the medium itself. A paper-like page layout on screen matched paper. *Moderate*.
- **Page-turn animations:** I found **no peer-reviewed study** on adult comprehension. The only related work is on children's storybooks, where animation of low-relevance elements pulled attention away from key content. **Claims that curl animations aid immersion or memory have no evidence behind them.**

---

## 3. Progress indicators and time-left estimates

- **Villar, Callegaro & Yang 2013**, *Social Science Computer Review* 31(6):744–762, a meta-analysis of 32 web-survey experiments (https://doi.org/10.1177/0894439313497468).
  - Constant-speed progress bars did **not** reduce drop-out.
  - Fast-to-slow indicators reduced drop-out. Slow-to-fast indicators **increased** it.
  - *Moderate as an analogy; this is not reading research.*
- **Harkin et al. 2016**, *Psychological Bulletin* 142(2):198–229 (https://doi.org/10.1037/bul0000025). Monitoring progress improves goal attainment (d = 0.40). The effect is larger when progress is made public or reported (d = 0.47–0.55) than when it is private (0.19). *Strong (general goals, not reading).*
- **Time-left estimates specifically:** no peer-reviewed reading study found. A "progress bars cut quit rates 24%" figure that circulates online has no traceable source. *Myth until shown otherwise.*
- **Implication:** progress cues are useful mainly as a spatial anchor (section 2) and as a self-monitoring tool. A noisy estimate that jumps backwards copies the slow-to-fast pattern that increased drop-out.

---

## 4. Mind-wandering, notifications and interruptions

- **Mind-wandering during reading:** Feng, D'Mello & Graesser 2013, *Psychonomic Bulletin & Review* 20:586–592 (https://doi.org/10.3758/s13423-012-0367-y). Mind-wandering occurred on about 36% of probes for easy texts and 42% for difficult ones, and it hurt comprehension more on difficult texts. Meta-analysis: r = −0.21 between mind-wandering and comprehension, stronger with age (Bonifacci et al. 2023, *PB&R*, https://doi.org/10.3758/s13423-022-02141-w). *Strong*.
- **Interruptions:** Foroughi et al. 2015, *JEP: General* 144(3):704–709 (https://doi.org/10.1037/xge0000074). Interruptions hurt comprehension but not recognition. A **15-second** pause before the interruption removed the harm. *Moderate* (an erratum corrected the effect sizes).
- **Notifications alone:** Stothart, Mitchum & Yehnert 2015, *JEP: HPP* 41(4):893–897 (https://doi.org/10.1037/xhp0000100). Simply *receiving* a notification, without touching the phone, disrupted an attention task about as much as calling or texting did. Kushlev, Proulx & Dunn 2016, CHI (https://doi.org/10.1145/2858036.2858359): having notifications on raised inattention and hyperactivity symptoms. *Moderate*.
- **Cost of interrupted work:** Mark, Gudith & Klocke 2008, CHI (https://doi.org/10.1145/1357054.1357072). Interrupted people worked faster but reported more stress, frustration and time pressure. *Moderate*.

---

## 5. Speed reading, RSVP and Bionic Reading

- **Rayner, Schotter, Masson, Potter & Treiman 2016**, *Psychological Science in the Public Interest* 17(1) (https://doi.org/10.1177/1529100615623267). There is a firm speed–accuracy trade-off. RSVP removes the eye movements that support comprehension. Reading a whole line or page in one fixation is "biologically impossible." Only modest gains come from practice. *Strong*.
- **Schotter, Tran & Rayner 2014**, *Psychological Science* 25(6):1218–1226 (https://doi.org/10.1177/0956797614531148). Blocking backward eye movements (regressions) reduces comprehension. *Strong*.
- **Benedetto et al. 2015**, *Computers in Human Behavior* 45:352–358, on the Spritz RSVP app (https://doi.org/10.1016/j.chb.2014.12.043). Readers blinked less (a sign of more visual fatigue), understood less of the literal content, and reported higher workload. *Moderate*. **This matters for eye strain: RSVP makes it worse.**
- **Bionic Reading: myth.** Snell 2024, *Acta Psychologica* 247:104304 (https://doi.org/10.1016/j.actpsy.2024.104304) timed 100 paragraphs and found no difference in reading time. A Readwise test with about 2,000 readers found 328 vs 325 wpm and identical comprehension (industry data, weak).
- **Speed norms:** Brysbaert 2019, *Journal of Memory and Language* 109:104047 (https://doi.org/10.1016/j.jml.2019.104047), covering 190 studies and about 18,500 readers. Silent reading averages **238 wpm for non-fiction and 260 wpm for fiction**, with most adults between 175 and 300. Reading aloud averages 183 wpm. **The common claim that the average reader manages 300+ wpm is an overestimate.** *Strong*.
- **Fonts and speed:** Wallace et al. 2022, *ACM TOCHI* 29(4):38 (https://doi.org/10.1145/3502222). A reader's fastest font is about 35% faster than their slowest, with no loss of comprehension. **Neither preference nor familiarity predicts which font is fastest.** *Moderate*.
- **Font size:** Rello, Pielot & Marcos 2016, CHI (https://doi.org/10.1145/2858036.2858204). Readability and comprehension improved up to 18 pt on the web. Line spacings of 0.8 and 1.8 were worse than 1.0–1.4. *Moderate*.
- **Line length:** Dyson & Haselgrove 2001, *IJHCS* 54:585–612 (https://doi.org/10.1006/ijhc.2001.0458). 55 characters per line gave the best comprehension and 100 cpl the fastest reading. *Moderate*.

---

## 6. Highlighting, annotation and spaced review

- **Dunlosky et al. 2013**, *Psychological Science in the Public Interest* 14(1):4–58 (https://doi.org/10.1177/1529100612453266). Highlighting and rereading rate **low utility**. Practice testing and distributed practice rate **high**. *Strong*. **Popular belief contradicted: highlighting feels productive but does little on its own.**
- **Yue, Storm, Kornell & Bjork 2015**, *Educational Psychology Review* 27:69–78 (https://doi.org/10.1007/s10648-014-9277-z). Highlighting gave a small benefit, mainly when rereading was massed rather than spaced. *Weak to moderate*.
- **Ben-Yehudah & Eshet-Alkalai 2018**, *Journal of Educational Multimedia and Hypermedia* 27(2):153–178 (https://eric.ed.gov/?id=EJ1174335). Instructed highlighting helped on **print only, not digital**. *Weak*.
- **Spacing:** Cepeda et al. 2006, *Psychological Bulletin* 132:354–380 (https://doi.org/10.1037/0033-2909.132.3.354), covering 317 experiments. Spaced review beats massed review, and the best gap between reviews grows with how long you need to remember. *Strong*.
- **Implication:** spaced review of highlights is useful only if it asks the reader to *recall* (a cloze or prompt), not just shows the highlight again. Re-showing highlights is the low-utility rereading that Dunlosky rated poorly.

---

## 7. Inline glossing, dictionary lookup and text-to-speech

- **Glosses:** Abraham 2008, *Computer Assisted Language Learning* 21(3):199–226, 11 studies (https://www.researchgate.net/publication/240511228). Computer-mediated glosses had a medium effect on second-language comprehension and a **large** effect on incidental vocabulary learning. *Moderate*, and it applies to second-language readers. Exact effect sizes **[unverified]**.
- **Reading while listening ("immersion reading"):** Clinton-Lisell 2023, *Educational Research: Theory and Practice* 34(3):133–155, 30 studies and 1,945 participants (https://commons.und.edu/ehb-fac/75/).
  - The overall benefit was trivial (g = .18).
  - It came only when the audio set the pace (g = .41). Self-paced: g = .06, not significant.
  - *Moderate*. **Popular belief contradicted: TTS alongside text is not a general comprehension booster for typical readers.**
- **TTS for reading disabilities:** Wood et al. 2018, *Journal of Learning Disabilities* 51(1):73–84 (https://doi.org/10.1177/0022219416688170). d ≈ 0.35, with lower estimates after correcting for publication bias. *Moderate*.

---

## 8. Habits, streaks and gamification

- **Lally et al. 2010**, *European Journal of Social Psychology* 40:998–1009 (https://doi.org/10.1002/ejsp.674). Automaticity rises along an asymptotic curve, and **missing a single day did not derail habit formation**. The widely quoted median of about 66 days (range 18–254) **[unverified in this session]**. *Moderate*. **The "21 days to form a habit" claim is a myth.**
- **Sailer & Homner 2020**, *Educational Psychology Review* 32:77–112 (https://doi.org/10.1007/s10648-019-09498-w). Gamification has small positive effects. The behavioural effects weaken in rigorous studies, and long-term data are nearly absent. *Moderate*.
- **Streaks:** an intact streak raises engagement and a broken one lowers it, more so when the user blames themselves (Silverman & Barasch 2023, *Journal of Consumer Research*, https://doi.org/10.1093/jcr/ucac029 **[unverified]**). Khan Academy reportedly removed streaks because losing them demotivated users (secondary source). *Weak*. Streaks reward showing up, which pulls against reading at your own pace and against Lally's finding that a missed day is harmless.

---

## 9. Eye strain, light and sleep

- **E-ink vs LCD:** Benedetto et al. 2013, *PLoS ONE* 8:e83676 (https://doi.org/10.1371/journal.pone.0083676). An LCD tablet caused more visual fatigue (fewer blinks, higher fatigue scale) than e-ink or paper, and e-ink did not differ from paper. A follow-up found high screen luminance increased fatigue (Benedetto et al. 2014, *Computers in Human Behavior*, https://lead.ube.fr/wp-content/uploads/2023/09/Benedetto_et_al._2014.pdf). *Moderate*.
- **Digital eye strain** affects 50% or more of computer users. Its main drivers are reduced blinking, dry eye, uncorrected vision and lack of breaks (Sheppard & Wolffsohn 2018, *BMJ Open Ophthalmology*, https://doi.org/10.1136/bmjophth-2018-000146). *Strong*.
- **The 20-20-20 rule:** scheduled 20-second breaks showed no effect on symptoms, reading speed or accuracy (Johnson & Rosenfield 2023, *Optometry and Vision Science*, https://pubmed.ncbi.nlm.nih.gov/36473088/). *Weak; the specific numbers are folklore.*
- **Blue-light glasses:** a Cochrane review of 17 RCTs found they probably make no difference to eye strain, with sleep effects indeterminate (Singh et al. 2023, CD013244, https://doi.org/10.1002/14651858.CD013244.pub2). **Myth for eye strain.**
- **Light polarity:** dark text on a light background beats light-on-dark for acuity and proofreading in both young and old readers (Piepenbrock et al. 2013, *Ergonomics* 56:1116–1124, https://doi.org/10.1080/00140139.2013.790485). *Moderate*. **"Dark mode is easier on the eyes" is not supported for reading performance**, though it lowers total light output at night.
- **Bedtime reading:**
  - Chang, Aeschbach, Duffy & Czeisler 2015, *PNAS* 112:1232–1237 (https://doi.org/10.1073/pnas.1418490112). Light-emitting e-readers before bed lengthened time to fall asleep, suppressed melatonin, delayed the body clock, reduced REM sleep and lowered alertness the next morning. *Strong (lab)*.
  - Grønli et al. 2016, *Sleep Medicine* 21:86–92 (https://doi.org/10.1016/j.sleep.2016.02.006). An iPad at about 58 lux vs a book at about 27 lux: deep sleep (slow-wave activity) was delayed, with no change in time to fall asleep. *Weak (small n)*.
  - Duraccio et al. 2021, *Sleep Health* (https://doi.org/10.1016/j.sleh.2021.03.005), 167 participants. Night Shift gave **no sleep benefit** over the same phone without it. *Moderate*. **Popular belief contradicted: warm tint alone does not fix sleep; total brightness and timing matter more.**
  - Gringras et al. 2015, *Frontiers in Public Health* (https://doi.org/10.3389/fpubh.2015.00233). Recommends a bedtime mode that shifts colour *and* lowers brightness.

---

## 10. Mobile ergonomics

- **Grip:** in Hoober's 2013 field observation of 1,333 people, about 49% held the phone one-handed (about two-thirds of those with the right thumb), 36% cradled it, and 15% used two hands. Grips change often. Source is secondary: https://parachutedesign.ca/blog/thumb-zone-ux/. *Weak to moderate*.
- **Target size:** Parhi, Karlson & Bederson 2006, MobileHCI (https://www.microsoft.com/en-us/research/wp-content/uploads/2006/01/parhi-mobileHCI06.pdf). Thumb targets should be at least **9.2 mm** for single taps and 9.6 mm for sequences. Android/Material guidance is **48 × 48 dp (about 9 mm)** with at least 8 dp spacing (https://m2.material.io/design/usability/accessibility.html). *Strong (standard)*.
- **Accidental touches:** Matero & Colley 2012, DIS (https://doi.org/10.1145/2317956.2318031). Filtering on touch duration and screen region rejected 79.6% of unintended touches while losing only 0.8% of intended ones. *Moderate*.

---

## Requirements for an Android EPUB reader (testable)

**Layout and navigation**
1. Paginated mode is the default. Continuous scrolling is offered as a toggle that persists per book. *Test: the mode survives an app restart; in A/B tests, plot-order recall is no worse under pagination.*
2. Page turns are instant, or use a fade or slide of 150 ms or less. Curl animation is off by default. *Test: frame timing under 16 ms per frame; no comprehension or retention cost shown in A/B.*
3. Text never reflows while reading. Page boundaries stay stable for a given font, size and viewport. *Test: the same position maps to the same page after rotating and rotating back.*
4. An always-available spatial cue: a thin position bar or page fraction, plus a visual chapter map. Jump-back returns to the previous position in one tap. *Test: users can place 16 events into the correct third of a book at least as well as without the cue (adapted Mangen 2019 task).*

**Typography and display**
5. Default body text at or above the equivalent of 18 px CSS at a typical viewing distance, adjustable in steps of 1 sp or less. Line height 1.2–1.5, with 0.8 and 1.8 excluded from defaults. *Rello 2016.*
6. Default line length of 50–75 characters. Wide screens and tablets get margins or columns, never 100+ cpl. *Dyson & Haselgrove 2001.*
7. A built-in font test: time the reader on short passages across at least 5 fonts, then suggest the fastest one rather than the one they prefer. *Wallace 2022. Test: the suggested font's measured speed is at least as fast as the user's chosen font.*
8. Default theme is dark text on a light background. Dark and sepia themes are available. Brightness is tied to ambient light, and the app does not force maximum luminance. *Piepenbrock 2013; Benedetto 2014.*
9. Text contrast of at least 4.5:1 in every theme, with an option for 7:1 (WCAG AA/AAA). *Test: automated contrast check on each theme.*
10. A night mode that lowers brightness **and** shifts colour warm. Do not market colour tint alone as protecting sleep. *Chang 2015; Duraccio 2021; Gringras 2015.*

**Attention**
11. A one-tap reading focus mode: pauses app notifications while the book is open and offers to turn on Android Do Not Disturb. Default on for sessions over 10 minutes. *Stothart 2015; Kushlev 2016. Test: the number of notification interruptions per session is logged and goes down.*
12. When focus is lost (app backgrounded for more than 30 s), reopening shows the last 1–2 sentences highlighted so the reader can find their place. *Foroughi 2015.*
13. No auto-advancing or RSVP mode marketed as a speed tool. If one is offered, label it as skimming. Do not ship Bionic or partial bolding as a speed feature. *Rayner 2016; Benedetto 2015; Snell 2024.*

**Progress and time estimates**
14. Time-left estimates use the reader's own median pace, with outliers removed. Before calibration, fall back to 238 wpm for non-fiction and 260 wpm for fiction. *Brysbaert 2019.*
15. Estimates must not rise as reading continues: smooth them, and show a range when uncertain. *Villar 2013. Test: the estimate never rises by more than 10% within a session.*
16. Progress displays can be hidden for readers who find them distracting.

**Annotation and review**
17. Highlights and notes in at most 2 taps. Export in an open format (Markdown or JSON).
18. Optional review that turns highlights into recall prompts (cloze), scheduled at growing intervals of about 1 day, 1 week and 1 month. Avoid plain re-display. *Dunlosky 2013; Cepeda 2006.*
19. Dictionary lookup by long-press opens as an overlay that covers no more than about 40% of the screen and keeps the reading position. An optional per-book vocabulary list. *Abraham 2008.*

**Audio**
20. TTS with word-level highlighting synced to the audio, speed 0.5–3×. Do not claim it improves comprehension for typical readers. *Clinton-Lisell 2023.*

**Habits**
21. Reading goals measured in minutes or pages, with weekly totals. Streaks are opt-in and forgiving (grace days or repair), because a missed day does not break habit formation. *Lally 2010; Harkin 2016; Silverman & Barasch 2023.*

**Touch and ergonomics**
22. Tap zones at least 48 dp; default 30% left (back) and 70% right (forward), mirrorable for left-handed use, with volume-key page turning. *Parhi 2006; Material.*
23. Accidental-turn guard: ignore touches shorter than about 50 ms, edge-palm contacts, and multi-touch. Provide undo for the last page turn (swipe back, with a one-tap toast for 3 s). *Matero & Colley 2012. Test: accidental turns per hour in held-phone logs.*
24. A primary reading menu reachable within the thumb's comfortable lower area. A portrait lock that persists.

**Eye-strain care (low-key)**
25. An optional break reminder every 30–60 minutes, framed as a blink-and-rest pause rather than "20-20-20 rule" health claims. *Sheppard & Wolffsohn 2018; Johnson & Rosenfield 2023.*

**Not checked in this session:** Mangen & Kuiken 2014, Abraham's exact effect sizes, Lally's 66-day figure, the Silverman & Barasch details, and any adult study on page-turn animation (none found).