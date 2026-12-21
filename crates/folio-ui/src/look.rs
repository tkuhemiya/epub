//! The sheets that change the page while it stays in view: type (DoD T1–T14), your own colours
//! (V2, V3) and light (V5–V8).

use folio_core::{
    Align, Face, Formatting, Palette, ParagraphStyle, Rgb, Schedule, ThemeMode, Typography, sun,
};
use rune::tok::{Family, TextStyle};
use rune::{El, Tx, col, el, row, text};

use crate::sheets::SIDE;
use crate::state::State;
use crate::style::{CAPTION, channel, color};
use crate::widgets::{LABEL, Paint, action, choice, group, line, pill, slider, stepper, toggle};
use crate::{Import, files, fonts};

fn body() -> El {
    col().px(SIDE).pb(8.0).gap(12.0)
}

fn note(words: &str, p: Paint) -> El {
    text(words.to_owned())
        .font(CAPTION)
        .color(p.muted)
        .wrap()
        .w_full()
}

pub fn text_sheet(s: &State, p: Paint) -> El {
    let mut sheet = body()
        .child(sizes(&s.look.typography, p))
        .child(line(p))
        .child(styles(s, p))
        .child(line(p))
        .child(faces(s, p));
    if s.book.as_ref().is_some_and(|b| b.about.look.is_some()) {
        sheet = sheet.child(
            row()
                .w_full()
                .child(action("use-for-all", "Use for all books", p).on_press(State::use_for_all)),
        );
    }
    sheet
}

/// Size (T2), line height (T4), margins (T10), letter and word spacing (T6).
fn sizes(t: &Typography, p: Paint) -> El {
    let percent = |v: f32| format!("{:.0}%", v * 100.0);
    let em = |v: f32| format!("{v:.2} em");
    col()
        .w_full()
        .child(stepper("size", "Size", percent(t.scale()), p, |s, by| {
            s.set_type(|t| t.with_scale(t.scale() + by * Typography::SCALE_STEP));
        }))
        .child(stepper(
            "line-height",
            "Line height",
            format!("{:.2}", t.line_height),
            p,
            |s, by| s.set_type(|t| t.with_line_height(t.line_height + by * 0.05)),
        ))
        .child(stepper(
            "margins",
            "Margins",
            percent(t.margin_fraction),
            p,
            |s, by| s.set_type(|t| t.with_margin(t.margin_fraction + by * 0.01)),
        ))
        .child(stepper(
            "letter-spacing",
            "Letter spacing",
            em(t.letter_spacing_em),
            p,
            |s, by| s.set_type(|t| t.with_letter_spacing(t.letter_spacing_em + by * 0.01)),
        ))
        .child(stepper(
            "word-spacing",
            "Word spacing",
            em(t.word_spacing_em),
            p,
            |s, by| s.set_type(|t| t.with_word_spacing(t.word_spacing_em + by * 0.02)),
        ))
}

/// One of a few, side by side, under what they're about.
fn options<T: Copy + 'static>(
    label: &str,
    picks: &[(&'static str, &str, bool, T)],
    p: Paint,
    pick: impl Fn(&mut State, T) + Clone + 'static,
) -> El {
    let mut picker = row().w_full().gap(8.0);
    for &(key, name, on, value) in picks {
        let pick = pick.clone();
        picker =
            picker.child(choice(key, name, on, p).on_press(move |s: &mut State| pick(s, value)));
    }
    group(label, p).child(picker)
}

fn styles(s: &State, p: Paint) -> El {
    let t = &s.look.typography;
    let indented = matches!(t.paragraph, ParagraphStyle::Indent(_));
    let formatting = s.look.formatting;
    col()
        .w_full()
        .gap(10.0)
        .child(options(
            "Alignment",
            &[
                ("align-left", "Left", t.align == Align::Left, Align::Left),
                (
                    "align-justify",
                    "Justified",
                    t.align == Align::Justify,
                    Align::Justify,
                ),
            ],
            p,
            |s, align| s.set_type(|t| Typography { align, ..t }),
        ))
        .child(options(
            "Paragraphs",
            &[
                (
                    "paragraph-indent",
                    "Indented",
                    indented,
                    Typography::default().paragraph,
                ),
                (
                    "paragraph-spaced",
                    "Spaced apart",
                    !indented,
                    ParagraphStyle::Spaced(0.75),
                ),
            ],
            p,
            |s, paragraph| s.set_type(|t| Typography { paragraph, ..t }),
        ))
        .child(options(
            "Moving through the book",
            &[
                ("mode-pages", "Pages", !s.look.scroll, false),
                ("mode-scroll", "Scrolling", s.look.scroll, true),
            ],
            p,
            |s, scroll| s.restyle(|l| l.scroll = scroll),
        ))
        .child(options(
            "Formatting",
            &[
                (
                    "formatting-mine",
                    "Yours",
                    formatting == Formatting::Mine,
                    Formatting::Mine,
                ),
                (
                    "formatting-publisher",
                    "Publisher’s",
                    formatting == Formatting::Publisher,
                    Formatting::Publisher,
                ),
                (
                    "formatting-plain",
                    "Plain",
                    formatting == Formatting::Plain,
                    Formatting::Plain,
                ),
            ],
            p,
            State::set_formatting,
        ))
        .child(note(
            match formatting {
                Formatting::Mine => "Your type, with the book’s structure.",
                Formatting::Publisher => "The book’s own sizes, spacing and fonts.",
                Formatting::Plain => "None of the book’s styling, for when it breaks the page.",
            },
            p,
        ))
}

/// Each face named in itself, at Inter's x-height so they look the same size (T3, T11).
fn faces(s: &State, p: Paint) -> El {
    let caption_x = CAPTION.size * fonts::x_height(Face::Inter);
    let imported = s.fonts.iter().map(|f| Face::Imported(*f));
    let mut faces = row().w_full().flex_wrap().gap(8.0);
    for face in Face::ALL.into_iter().chain(imported) {
        let style = TextStyle {
            family: Family::Named(face.family()),
            size: caption_x / fonts::x_height(face),
            ..CAPTION
        };
        let label = text(face.label()).font(style).color(p.ink);
        let on = s.look.typography.face == face;
        faces = faces.child(
            pill(format!("face-{}", face.id()), label, on, p)
                .on_press(move |s: &mut State| s.set_face(face)),
        );
    }
    group("Font", p).child(faces).child(
        row().w_full().child(
            action("import-font", "Add a font (.ttf, .otf)", p)
                .on_press(|_: &mut State, tx: &mut Tx| files::take(Import::Font, tx)),
        ),
    )
}

const PAGES: [Rgb; 6] = [
    Rgb(0xF7, 0xF5, 0xF0),
    Rgb(0xF1, 0xE4, 0xC9),
    Rgb(0xDD, 0xE8, 0xDC),
    Rgb(0xDC, 0xE4, 0xEE),
    Rgb(0x2B, 0x2B, 0x2E),
    Rgb(0x00, 0x00, 0x00),
];
const INKS: [Rgb; 6] = [
    Rgb(0x1A, 0x1A, 0x1A),
    Rgb(0x43, 0x34, 0x22),
    Rgb(0x1E, 0x3A, 0x5F),
    Rgb(0xC8, 0xB2, 0x96),
    Rgb(0xD9, 0xD4, 0xCC),
    Rgb(0xB9, 0xD3, 0xB4),
];

/// V2: any page and text colour. V3: the contrast between them, and a warning when it's low.
pub fn colours(s: &State, p: Paint, width: f32) -> El {
    let now = p.palette;
    let contrast = if now.low_contrast() {
        format!(
            "Contrast {:.1}:1. Text under {:.1}:1 is hard to read.",
            now.contrast(),
            Palette::LOW_CONTRAST
        )
    } else {
        format!("Contrast {:.1}:1.", now.contrast())
    };
    let own = matches!(s.look.theme, ThemeMode::Custom(_));
    let mut sheet = body().child(
        text(contrast)
            .key("contrast")
            .font(LABEL)
            .color(p.ink)
            .wrap()
            .w_full(),
    );
    if !own {
        sheet = sheet.child(note("Pick a colour to start from the theme you have.", p));
    }
    sheet
        .child(colour_group("page", "Page", now.page, &PAGES, width, p))
        .child(colour_group("ink", "Text", now.text, &INKS, width, p))
}

/// The palette with its page or text colour changed.
fn with(now: Palette, page: bool, c: Rgb) -> ThemeMode {
    ThemeMode::Custom(if page {
        Palette::custom(now.text, c)
    } else {
        Palette::custom(c, now.page)
    })
}

fn colour_group(
    key: &'static str,
    label: &str,
    now: Rgb,
    picks: &[Rgb],
    width: f32,
    p: Paint,
) -> El {
    let page = key == "page";
    let mut swatches = row().w_full().justify_between();
    for &c in picks {
        let palette = p.palette;
        swatches = swatches.child(
            row()
                .key(format!("{key}-{}", c.hex().trim_start_matches('#')))
                .size(48.0, 48.0)
                .center()
                .role("button")
                .label(format!("{label} {}", c.hex()))
                .a11y_selected(c == now)
                .child(
                    el().size(36.0, 36.0)
                        .radius(18.0)
                        .fill(color(c))
                        .border(if c == now { 3.0 } else { 1.0 }, p.ink.alpha(0.5)),
                )
                .on_press(move |s: &mut State| s.set_theme(with(palette, page, c))),
        );
    }
    let mut sheet = group(label, p).child(swatches);
    let channels: [(&'static str, &str, u8); 3] = if page {
        [
            ("page-red", "Red", now.0),
            ("page-green", "Green", now.1),
            ("page-blue", "Blue", now.2),
        ]
    } else {
        [
            ("ink-red", "Red", now.0),
            ("ink-green", "Green", now.1),
            ("ink-blue", "Blue", now.2),
        ]
    };
    for (i, (key, name, value)) in channels.into_iter().enumerate() {
        let palette = p.palette;
        let moved = move |s: &mut State, v: f32, done: bool, _: &mut Tx| {
            let mut c = [now.0, now.1, now.2];
            if let Some(slot) = c.get_mut(i) {
                *slot = channel(v);
            }
            let theme = with(palette, page, Rgb(c[0], c[1], c[2]));
            s.try_look(|l| l.theme = theme);
            if done {
                s.keep_look();
            }
        };
        let label = text(name.to_owned()).font(CAPTION).color(p.muted).w(52.0);
        sheet = sheet.child(row().w_full().center_y().child(label).child(slider(
            key,
            name,
            f32::from(value) / 255.0,
            width - 52.0,
            &[],
            p,
            moved,
        )));
    }
    sheet
}

/// "21:30" from minutes after midnight.
fn time(minutes: u16) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// `minutes` moved by quarter hours, around the clock.
fn quarter(minutes: u16, by: f32) -> u16 {
    let step = if by > 0.0 { 15 } else { 1440 - 15 };
    (minutes + step) % 1440
}

const EVENING: Schedule = Schedule::Between { on: 1290, off: 390 };

pub fn light(s: &State, p: Paint, width: f32) -> El {
    let light = &s.prefs.light;
    let warmth = group("Warmth", p)
        .child(slider(
            "warmth",
            "Warmth",
            light.warmth,
            width,
            &[],
            p,
            |s: &mut State, v, done, _: &mut Tx| {
                s.prefs.light.warmth = v;
                s.prefs.light.warm = v > 0.01;
                if done {
                    s.save_prefs();
                }
            },
        ))
        .child(
            toggle("warm", "Warm the screen now", light.warm, p)
                .on_press(|s: &mut State| s.adjust(|p| p.light.warm = !p.light.warm)),
        );
    let brightness = group("Brightness", p)
        .child(slider(
            "brightness-slider",
            "Brightness",
            light.brightness.unwrap_or(0.5),
            width,
            &[],
            p,
            |s: &mut State, v, done, _: &mut Tx| {
                s.prefs.light.brightness = Some(v);
                if done {
                    s.save_prefs();
                }
            },
        ))
        .child(
            toggle(
                "brightness-phone",
                "Follow the phone",
                light.brightness.is_none(),
                p,
            )
            .on_press(|s: &mut State| {
                s.adjust(|p| {
                    p.light.brightness = match p.light.brightness {
                        Some(_) => None,
                        None => Some(0.5),
                    };
                });
            }),
        )
        .child(note(
            "Or swipe up and down the left edge of the page. The lowest settings are darker than the phone’s own.",
            p,
        ));
    body()
        .child(
            toggle("bedtime", "Bedtime: warm and dim", light.bedtime, p)
                .on_press(|s: &mut State| s.adjust(|p| p.light.bedtime = !p.light.bedtime)),
        )
        .child(line(p))
        .child(warmth)
        .child(schedule(s, p))
        .child(note(
            "Samsung’s Eye Comfort Shield warms the screen too. With both on, pages look warmer than with either alone.",
            p,
        ))
        .child(line(p))
        .child(brightness)
}

/// V6: on at a set time or at sunset, worked out from the phone's time zone.
fn schedule(s: &State, p: Paint) -> El {
    let now = s.prefs.light.schedule;
    let set = |schedule: Option<Schedule>| {
        move |s: &mut State| match schedule {
            Some(schedule) => s.adjust(|p| p.light.schedule = schedule),
            None => s.warm_at_sunset(),
        }
    };
    let between = matches!(now, Schedule::Between { .. });
    let sunset = matches!(now, Schedule::Sun { .. });
    let picks = row()
        .w_full()
        .gap(8.0)
        .child(
            choice("schedule-off", "Never", now == Schedule::Off, p)
                .on_press(set(Some(Schedule::Off))),
        )
        .child(choice("schedule-sun", "Sunset to sunrise", sunset, p).on_press(set(None)))
        .child(
            choice("schedule-times", "Set times", between, p).on_press(set(Some(if between {
                now
            } else {
                EVENING
            }))),
        );
    let mut group = group("Warm by itself", p).child(picks);
    if let Schedule::Between { on, off } = now {
        group = group
            .child(stepper("schedule-on", "From", time(on), p, move |s, by| {
                s.adjust(|p| {
                    p.light.schedule = Schedule::Between {
                        on: quarter(on, by),
                        off,
                    };
                });
            }))
            .child(stepper(
                "schedule-off-at",
                "Until",
                time(off),
                p,
                move |s, by| {
                    s.adjust(|p| {
                        p.light.schedule = Schedule::Between {
                            on,
                            off: quarter(off, by),
                        };
                    });
                },
            ));
    }
    group
}

impl State {
    /// Follows the sun where the phone's time zone says it is (V6).
    fn warm_at_sunset(&mut self) {
        let zone = self.shelf.as_ref().and_then(|s| s.time_zone());
        let Some((lat, lon)) = zone.as_deref().and_then(sun::place_of) else {
            self.open_error =
                Some("The phone’s time zone doesn’t say where it is. Set times instead.".into());
            return;
        };
        self.adjust(|p| p.light.schedule = Schedule::Sun { lat, lon });
    }

    /// V7: a swipe along the edge of the page. The whole height of the screen is a little more
    /// than the whole range. Sideways, it is an ordinary swipe.
    pub fn dim(&mut self, dx: f32, dy: f32, height: f32, done: bool) {
        const STARTS: f32 = 10.0;
        if self.dimming.is_none() && dy.abs() > STARTS && dy.abs() > dx.abs() {
            self.dimming = Some(self.prefs.light.brightness.unwrap_or(0.5));
        }
        if let Some(from) = self.dimming {
            let to = from - dy / (height * 0.8).max(1.0);
            self.prefs.light.brightness = Some(to.clamp(0.0, 1.0));
        }
        if done {
            if self.dimming.take().is_some() {
                self.save_prefs();
            } else {
                self.swipe(dx, dy);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{quarter, time};

    #[test]
    fn times_step_around_midnight() {
        assert_eq!(time(quarter(1425, 1.0)), "00:00");
        assert_eq!(time(quarter(0, -1.0)), "23:45");
    }
}
