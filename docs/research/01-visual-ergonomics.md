I've written the report below. It draws on about 45 web searches plus full-text checks of Chang 2015, Piepenbrock 2013, the Cochrane summary and Zhou 2021. The session's web-search limit ran out near the end. Three things therefore rest on abstracts or secondary summaries: the 3:1 contrast figure attributed to ISO 9241-303, the details of the OLED flicker studies, and the IJHCI 2024 colour-temperature study (I couldn't get its authors).

# Visual ergonomics for long-session phone reading: an evidence review

**Ratings:** **Strong** means meta-analysis, RCTs or consistent replication. **Moderate** means several controlled studies with some caveats. **Weak** means small, short, single-study or mechanistic work. **Myth** means popular belief that the evidence contradicts.

---

## 1. Digital eye strain (DES / computer vision syndrome)

**Prevalence: about 50% or more of heavy screen users (moderate).**
- Sheppard & Wolffsohn (2018), *BMJ Open Ophthalmology*, narrative review: DES prevalence is estimated at 50% or more of computer users, and pooled dry-eye prevalence in computer users is 49.5% (range 9.5–87.5%). The authors warn that the studies define it differently, so the pooled figure means little on its own. https://research.aston.ac.uk/en/publications/digital-eye-strain-prevalence-measurement-and-amelioration/
- Portello et al. (2012), *Ophthalmic & Physiological Optics*: 520 NYC office workers. About 40% reported tired eyes at least half the time, 32% dry eye and 31% discomfort. Symptoms rose with daily screen hours and were higher in women. https://onlinelibrary.wiley.com/doi/10.1111/j.1475-1313.2012.00936.x
- Wolffsohn et al. (2023), TFOS Lifestyle report, *The Ocular Surface* 28:213–252, the most complete consensus review. https://pubmed.ncbi.nlm.nih.gov/37062428/

**Blink rate: the "screens halve your blinking" claim is overstated (moderate).**
- Chu, Rosenfield & Portello (2014), *Optometry & Vision Science* 91:297: when task and luminance were matched to hard copy, blink rate was the same (14.9 vs 13.6 per minute, p=0.58). Incomplete blinks were higher on screen (7.0% vs 4.3%). The authors attribute the earlier "blink reduction" findings to cognitive demand, not the screen. https://journals.lww.com/optvissci/Abstract/2014/03000/Blink_Patterns___Reading_from_a_Computer_Screen.9.aspx
- A metronome study that doubled blink rate (about 11 to 23.5 per minute) did not significantly reduce symptoms (IOVS abstract). https://iovs.arvojournals.org/article.aspx?articleid=2369903
- **Popular belief vs evidence:** blink reminders are a weak intervention. Dry-eye symptoms are real, but forced blinking alone hasn't been shown to fix them.

**Causes (moderate):** ocular surface and tear-film problems, close working distance, small text, and uncorrected refractive error or presbyopia. Rosenfield (2011), *OPO*, review: https://doi.org/10.1111/j.1475-1313.2011.00834.x

---

## 2. Polarity: light mode vs dark mode

**Positive polarity (dark text on a light background) gives better acuity and proofreading, especially at small sizes (strong for performance).**
- Piepenbrock, Mayr, Mund & Buchner (2013), *Ergonomics* 56(7):1116–1124: the positive-polarity advantage in acuity and proofreading held for both younger and older adults. "Recommended for all ages." https://www.psychologie.hhu.de/fileadmin/redaktion/Oeffentliche_Medien/Fakultaeten/Mathematisch-Naturwissenschaftliche_Fakultaet/Psychologie/AAP/Publikationen/2013/Piepenbrock-2013-Positive_display_polarity_is_.pdf
- Piepenbrock, Mayr & Buchner (2014), *Human Factors*: at 8, 10, 12 and 14 pt, the advantage grows as text gets smaller. https://www.researchgate.net/publication/264940298
- Piepenbrock et al., *Ergonomics*: pupils are smaller under positive polarity, which plausibly increases depth of field. https://www.researchgate.net/publication/264903980
- Buchner & Baumgartner (2007), *Ergonomics*: the advantage holds across ambient lighting conditions. Buchner, Mayr & Brandt (2009) show the mechanism is **higher overall display luminance**, not polarity as such. https://www.researchgate.net/publication/26326659

**Glance legibility and age (moderate).**
- Dobres, Chahine & Reimer (2017), *Applied Ergonomics* 60:68–73: legibility thresholds got worse in dark surroundings **only for negative-polarity text**. Bright surroundings improved all conditions. https://www.sciencedirect.com/science/article/abs/pii/S0003687016302459
- Dobres et al. (2016), *Ergonomics* 59: the age-related legibility decline was steepest for negative polarity. https://jdobr.es/pdf/Dobres-etal-2016-Ergonomics-Typeface.pdf

**Astigmatism and halation (weak).** The idea is that light text on black dilates the pupil, which exposes more optical aberration and makes glyphs bloom. The mechanism is plausible because it is consistent with the pupil-size findings above. However, I found no peer-reviewed trial that measures halation on phone text. The sources are accessibility and vendor guides, e.g. https://www.levelaccess.com/blog/accessibility-for-people-with-astigmatism/

**Choroid and myopia (weak).** Aleman, Wang & Schaeffel (2018), *Scientific Reports* 8:10840: one hour of black-on-white reading thinned the choroid, and white-on-black thickened it. https://www.nature.com/articles/s41598-018-28904-x. Hoseini-Yazdi et al. (2021) **failed to replicate** this. It is a short-term surrogate marker and not evidence about myopia outcomes.

**Popular belief vs evidence:** "Dark mode is easier on the eyes" is a **myth for reading performance** in lit environments. Dark mode is reasonable in a dark room because it reduces glare and total light, but legibility is worse, particularly for small text, older readers and probably people with astigmatism.

---

## 3. Luminance, contrast and ambient matching

- **Contrast standards (moderate):** WCAG 2.x requires at least 4.5:1 for body text (AA) and 7:1 (AAA). https://www.w3.org/WAI/WCAG21/Understanding/contrast-minimum.html. A 3:1 minimum is widely attributed to ISO 9241-3/-303, but I couldn't confirm it in the standard's own text. https://www.w3.org/TR/2008/WD-UNDERSTANDING-WCAG20-20080430/visual-audio-contrast-contrast.html
- **Display luminance (moderate):** ISO 9241-303:2011 §5.2.3 says luminance must exceed a minimum that depends on ambient light. For a 500 lx office with positive polarity, 100–150 cd/m² is "often recommended." https://cdn.standards.iteh.ai/samples/57992/bddfd91165b444f6b9815a6993feadc5/ISO-9241-303-2011.pdf
- **Matching brightness to ambient light (moderate):** Zhou et al. (2021), *Applied Sciences* 11:4108 (n=33, evening, 0–100 lx). Optimal screen luminance rises with ambient light: about 21–36 cd/m² at 0 lx and 35–75 cd/m² at 100 lx. Fitted comfort line: L(cd/m²) ≈ 0.47 × E(lx) + 21. Recommended evening range: 20–75 cd/m², ideally with ambient light of at least 13 lx. https://www.mdpi.com/2076-3417/11/9/4108. Caveat: 30-second exposures and a desktop screen.
- **Don't read in total darkness (moderate):** Antona et al. (2018), *Applied Ergonomics* 68:12–17: symptoms after smartphone reading were worse than after paper, and worse again in the dark than in room light. https://www.sciencedirect.com/science/article/abs/pii/S0003687017302351

---

## 4. Blue light, sleep and melatonin

**Bright, prolonged evening screen use does affect sleep (strong in the lab; effect sizes are modest).**
- Chang, Aeschbach, Duffy & Czeisler (2015), *PNAS* 112:1232–1237. n=12, crossover, iPad at full brightness, about 4 hours per evening for 5 evenings, otherwise very dim room light. Compared with a printed book: melatonin suppressed by 55% (vs none), melatonin onset more than 1.5 hours later, sleep latency about 10 minutes longer (25.7 vs 15.8 min), REM about 12 minutes shorter, and lower alertness the next morning. Total sleep time and sleep efficiency did not differ. https://www.pnas.org/doi/10.1073/pnas.1418490112
- **Critiques:** the sample was small, and the conditions (4 hours at maximum brightness in near-darkness) are extreme. A published PNAS letter, "Real life trumps laboratory," disputes real-world relevance. https://www.pnas.org/doi/full/10.1073/pnas.1500717112
- **Intensity matters as much as colour.** Schöllhorn et al. (2023), *Communications Biology* 6:228 (n=72): with luminance held constant, low-melanopic display light shortened sleep latency and reduced melatonin suppression and phase delay compared with high-melanopic light, in a dose-dependent way. https://www.nature.com/articles/s42003-023-04598-4
- Gringras et al. (2015), *Frontiers in Public Health*: tablets and phones emit short-wavelength-enriched light, and a front-lit e-ink Paperwhite emitted much less. Tablet exposure of 1–2 hours significantly suppressed melatonin. The authors call for "bed modes" that cut short-wavelength output *and* brightness. https://www.ncbi.nlm.nih.gov/pmc/articles/PMC4602096/
- **Consensus target:** Brown et al. (2022), *PLoS Biology*: no more than 10 lux melanopic EDI at the eye from 3 hours before bed, and no more than 1 lux during sleep. https://journals.plos.org/plosbiology/article?id=10.1371/journal.pbio.3001571

**Night Shift-style colour shifting by itself (weak to null evidence of benefit).**
- Nagare, Plitnick & Figueiro (2019), *Lighting Research & Technology* 51(3): Night Shift on an iPad at unchanged brightness did not prevent melatonin suppression. Shifting the spectrum without dimming "may be insufficient." https://journals.sagepub.com/doi/abs/10.1177/1477153517748189
- Duraccio et al. (2021), *Sleep Health*: actigraphy in emerging adults showed no differences in sleep between phone with Night Shift, phone without it, and no phone. https://pubmed.ncbi.nlm.nih.gov/33867308/
- **Popular belief vs evidence:** "Turning on the warm filter fixes screen-related sleep problems" is a **myth**. Dimming, shorter exposure and lower melanopic dose are what move the outcome.

**Blue-blocking lenses (low certainty, no benefit shown).** Singh et al. (2023), Cochrane CD013244: 17 RCTs with 619 participants. The lenses may not reduce short-term eye strain (low certainty). Sleep evidence is very low certainty and mixed. No study assessed macular protection. https://www.cochrane.org/evidence/CD013244_blue-light-filtering-spectacle-lenses-visual-performance-macular-back-part-eye-protection-and. The AAO says screen blue light has not been shown to damage the eye and does not recommend blue-light glasses. https://www.aao.org/eye-health/tips-prevention/are-computer-glasses-worth-it
- **Myth:** "Screen blue light damages the retina."

---

## 5. Colour temperature, sepia and tinted backgrounds

- **Warm tints for comfort (weak, and conflicting):** In an *IJHCI* 2024 study (n=36; authors not retrieved), the 2800 K display setting produced the **most** fatigue in both day and night ambient light. 4500 K was best at 3 lux, and 4500–6500 K with dark mode was best at 450 lux. https://www.tandfonline.com/doi/abs/10.1080/10447318.2024.2305982. A mobile comfort model found background chromaticity (CCT and Duv) dominated comfort, with no main effect of ambient CCT. https://www.researchgate.net/publication/363224518_A_model_to_predict_visual_comfort_for_mobile_displays
- **Sepia or off-white (weak):** I found no controlled study of sepia on e-readers. The closest is a 2025 *Frontiers in Psychology* study: a light green background beat white for Chinese reading but made no difference for English. https://www.frontiersin.org/journals/psychology/articles/10.3389/fpsyg.2025.1627013/full. Sepia's plausible benefit is mostly lower luminance and less short-wavelength light, which a brightness control also delivers.
- **Popular belief vs evidence:** "Sepia or amber reduces eye strain" is **unproven**. It is a legitimate preference option. Treat very warm settings (below about 3000 K) as a sleep-related tool, not a comfort one.

---

## 6. Display technology: flicker, refresh rate, OLED blacks

- **PWM flicker (weak for fatigue; moderate for stroboscopic visibility):** IEEE 1789-2015 links invisible flicker to headaches and eyestrain in sensitive people. Low-risk guidance is commonly summarised as above about 3 kHz at full modulation. https://www.lisungroup.com/wp-content/uploads/2020/02/IEEE-2015-STANDARDS-1789-Standard-Free-Download.pdf
  - Wu et al. (2023), *SID Digest* 51.1: no difference in subjective or objective fatigue across PWM at 360–1920 Hz and DC dimming, after about 35 minutes in the dark. https://www.researchgate.net/publication/372893230
  - A stroboscopic study (2025) found phantom-array artefacts visible at 480 and 960 Hz below 40 cd/m², and invisible at 1920 Hz or above. https://www.researchgate.net/publication/395010356
  - Sun et al. (2025), n=36: PWM vs DC made no difference to subjective fatigue or near-point accommodation, but did change critical flicker fusion. https://www.researchgate.net/publication/399271521
  - **Implication:** flicker sensitivity varies a lot between people. An app can't control PWM, but it can avoid pushing the panel into its low-brightness PWM range (see requirements).
- **Refresh rate (no evidence):** I found no peer-reviewed study showing that 120 Hz reduces reading fatigue compared with 60 Hz. Paging produced less fatigue than scrolling in one study. https://ieeexplore.ieee.org/stampPDF/getPDF.jsp?arnumber=9363189
- **True-black OLED smearing (engineering fact, no ergonomics data):** pixels switching on from fully off respond slowly, which causes dark trails while scrolling, and it gets worse at low brightness. The sources are forums and test sites, e.g. https://en.wikipedia.org/wiki/Display_motion_blur. Dark grey (#121212 or similar) avoids it.

---

## 7. E-ink vs LCD vs OLED

- Benedetto et al. (2013), *PLoS ONE* 8:e83676 (n=12): LCD tablet reading reduced blink rate and pupil size and raised reported fatigue compared with e-ink and paper. E-ink and paper did not differ. https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0083676
- Siegenthaler et al. (2012), *OPO*: LCD and e-ink were "very similar" on subjective and objective strain measures. "It is not the technology itself, but rather the image quality." https://link.springer.com/article/10.1111/j.1475-1313.2012.00928.x
- Siegenthaler et al. (2011), *Displays* 32:268–273: e-ink reading eye movements look like print. https://www.sciencedirect.com/science/article/abs/pii/S0141938211000497
- **Rating: weak to moderate.** Results conflict and the samples are small. Image quality, luminance and contrast matter more than the panel type.

---

## 8. Breaks, the 20-20-20 rule, distance, accommodation and myopia

- **20-20-20 (weak):** Talens-Estarelles et al. (2023), *Contact Lens & Anterior Eye* 46:101744 (n=29): two weeks of reminders reduced symptoms, but the benefit was gone a week after stopping and there was no change in clinical signs. https://research.aston.ac.uk/en/publications/the-effects-of-breaks-on-digital-eye-strain-dry-eye-and-binocular/. Johnson & Rosenfield (2023), *Optometry & Vision Science* 100:52–56 (n=30): 20-second breaks every 5, 10 or 20 minutes had no effect on symptoms, speed or accuracy over 40 minutes. https://journals.lww.com/optvissci/abstract/2023/01000/20_20_20_rule__are_these_numbers_justified_.9.aspx. **Popular belief vs evidence:** the specific numbers are folklore. Breaks in general are reasonable, but longer breaks haven't been well tested.
- **Viewing distance (moderate):** Bababekova et al. (2011), *Optometry & Vision Science* 88:795: people hold phones at 32–36 cm, closer than the 40 cm typical for print, with small text (0.8–1.1 M). https://onlinelibrary.wiley.com/doi/10.1097/OPX.0b013e3182198792. Long et al. (2017), *Clinical & Experimental Optometry* 100:133: over 60 minutes of phone reading, distance shrank to about 30 cm, and symptom increase correlated with that shrinking (ρ=−0.51). https://pubmed.ncbi.nlm.nih.gov/34011725/
- **Near work and myopia (moderate association, causality uncertain):** Huang et al. (2015), *PLoS ONE*: OR 1.14 for more near work, and +2% odds per dioptre-hour per week. Incidence analysis was null. https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0140419. Foreman et al. (2021), *Lancet Digital Health*: smart-device time OR 1.26 (CI 1.00–1.60), and 1.77 combined with computers, with high heterogeneity. https://pubmed.ncbi.nlm.nih.gov/34625399/
- **Outdoor time (strong):** He et al. (2015), *JAMA* 314:1142, cluster RCT: an extra 40 minutes outdoors per school day gave 3-year myopia incidence of 30.4% vs 39.5%. https://jamanetwork.com/journals/jama/fullarticle/2441261

---

## Product requirements for an Android EPUB reader

Each requirement is followed by its evidence rating in brackets.

1. **Default theme is positive polarity.** Use near-black text (about #1A1A1A to #222) on off-white (about #F5F3EE to #FAFAF7). Contrast must be at least 7:1 and should not be pure #000 on #FFF. *Test:* automated contrast check on every built-in theme. [Strong]
2. **Every theme, user-defined ones included, keeps contrast at or above 4.5:1** and warns when it drops below. [Moderate, WCAG]
3. **Dark theme uses dark grey, not true black.** Background luminance at least about #121212, text off-white (about #E0E0E0, at least 7:1). Offer pure black only as an opt-in "OLED black" mode. *Test:* no visible trailing in 120 Hz scroll capture at minimum brightness. [Weak for halation and smear, but low cost]
4. **Dark theme switches on automatically only when ambient light is under about 10 lux,** from the light sensor with hysteresis. Never force it in lit rooms. If the user picks dark mode, nudge the font up one step. [Moderate: Dobres 2017, Piepenbrock 2014]
5. **Optional app-level brightness follows ambient light.** Target page luminance of about 0.47 × lux + 21 cd/m², clamped to 20–150 cd/m². *Test:* measure with a photometer at 0, 25, 100 and 500 lx. [Moderate: Zhou 2021, ISO 9241-303]
6. **"Below system minimum" dimming is done by darkening the page colours,** not by lowering the hardware backlight below about 40–50% (PWM-safe mode). This keeps OLED panels out of their low-frequency PWM range for flicker-sensitive users. *Test:* photodiode flicker capture shows no modulation added by the app. [Weak, but aimed at a known risk group]
7. **Bedtime mode** starts at a user-set time minus 3 hours. It cuts luminance, aiming at 10 lux or less melanopic EDI at 30 cm, and lowers melanopic content with a warm palette. The copy must not claim that colour alone protects sleep. [Strong for dose; null for colour-only]
8. **The warm tint is a continuous control,** with the default no warmer than about 4000–4500 K for daytime comfort. Very warm settings (below 3000 K) are labelled as an evening option. [Weak]
9. **Default body size is at least 1.2 M equivalent at 35 cm,** roughly 9–10 pt physical (about 16–18 sp on a typical phone). The size control goes to at least 200%. [Moderate: Bababekova 2011, Piepenbrock 2014]
10. **Paginated mode is the default,** with no animation or an instant page-turn option. Scrolling stays available. [Weak]
11. **An optional, gentle break prompt** appears after about 30–60 minutes of continuous reading and suggests looking into the distance or stepping outside. Don't market it as a medical "20-20-20" fix. [Weak]
12. **Optional distance coaching** uses the front camera's face size, only when the user turns it on. Warn if the face is closer than about 30 cm for longer than 1 minute. [Moderate association: Long 2017]
13. **Small-light warning:** if ambient light is under about 5 lux and the screen is bright, suggest turning on a room light. [Moderate: Antona 2018]
14. **No blue-light health claims anywhere in copy or the store listing** (no "protects your retina", no "reduces eye strain"). [Cochrane 2023, AAO]
15. **Line and margin defaults** (not tested above; based on general typography practice): 1.4–1.6 line height, 45–75 characters per line, and user control over both.