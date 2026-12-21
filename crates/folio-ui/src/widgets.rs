//! The small controls sheets are made of. Every target is at least 48 dp tall (DoD I1).

use folio_core::Palette;
use rune::tok::TextStyle;
use rune::{Color, Drag, El, Icon, Phase, Tx, col, el, icon, row, text};

use crate::State;
use crate::style::{CAPTION, TABULAR, color};

/// The colours chrome is drawn in, from the page's palette.
#[derive(Debug, Clone, Copy)]
pub struct Paint {
    pub palette: Palette,
    pub ink: Color,
    pub muted: Color,
    pub sheet: Color,
}

impl Paint {
    pub fn new(palette: Palette) -> Self {
        Self {
            palette,
            ink: color(palette.text),
            muted: color(palette.muted),
            sheet: color(palette.sheet()),
        }
    }
}

pub const LABEL: TextStyle = TextStyle::new(15.0, 400.0);
pub const TITLE: TextStyle = TextStyle::new(17.0, 600.0);
const HEADING: TextStyle = TextStyle::new(12.0, 600.0);

pub static CLOSE: Icon = Icon {
    name: "folio-close",
    view: 24.0,
    body: r#"<path d="M6 6l12 12M18 6L6 18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};
pub static MORE: Icon = Icon {
    name: "folio-more",
    view: 24.0,
    body: r#"<path d="M12 5.5v.01M12 12v.01M12 18.5v.01" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round"/>"#,
};

pub fn heading(label: &str, p: Paint) -> El {
    text(label.to_owned()).font(HEADING).color(p.muted)
}

/// 48 dp hit target around a 38 dp pill.
pub fn pill(key: impl Into<String>, label: El, selected: bool, p: Paint) -> El {
    let fill = p.ink.alpha(if selected { 0.16 } else { 0.05 });
    row()
        .key(key.into())
        .h(48.0)
        .center()
        .role("button")
        .a11y_selected(selected)
        .child(
            row()
                .h(38.0)
                .px(14.0)
                .center()
                .radius(19.0)
                .fill(fill)
                .child(label),
        )
}

pub fn choice(key: impl Into<String>, label: &str, selected: bool, p: Paint) -> El {
    pill(
        key,
        text(label.to_owned()).font(CAPTION).color(p.ink),
        selected,
        p,
    )
}

/// An outlined button that shares its row's width.
pub fn action(key: &'static str, label: &str, p: Paint) -> El {
    row()
        .key(key)
        .grow(1.0)
        .h(48.0)
        .center()
        .radius(24.0)
        .border(1.0, p.ink.alpha(0.18))
        .role("button")
        .child(text(label.to_owned()).font(CAPTION).color(p.ink))
}

pub fn icon_button(key: impl Into<String>, i: &'static Icon, label: &str, p: Paint) -> El {
    row()
        .key(key.into())
        .size(48.0, 48.0)
        .center()
        .radius(24.0)
        .role("button")
        .label(label.to_owned())
        .child(icon(i, 22.0).color(p.ink))
}

/// A setting with a button either side of its value: `{key}-down` and `{key}-up`.
pub fn stepper(
    key: &str,
    label: &str,
    value: String,
    p: Paint,
    step: impl Fn(&mut State, f32) + Clone + 'static,
) -> El {
    let button = |suffix: &str, sign: &str, by: f32| {
        let step = step.clone();
        row()
            .key(format!("{key}-{suffix}"))
            .size(56.0, 48.0)
            .center()
            .role("button")
            .label(format!(
                "{} {}",
                if by > 0.0 { "More" } else { "Less" },
                label.to_lowercase()
            ))
            .on_press(move |s: &mut State| step(s, by))
            .child(
                row()
                    .size(48.0, 36.0)
                    .center()
                    .radius(18.0)
                    .fill(p.ink.alpha(0.07))
                    .child(text(sign.to_owned()).font(TITLE).color(p.ink)),
            )
    };
    setting(label, p)
        .child(button("down", "−", -1.0))
        .child(
            row().w(64.0).center().child(
                text(value)
                    .key(format!("{key}-value"))
                    .font(TABULAR)
                    .color(p.ink),
            ),
        )
        .child(button("up", "+", 1.0))
}

/// A row with a label at its start and room for a control at its end.
pub fn setting(label: &str, p: Paint) -> El {
    row().w_full().h(48.0).center_y().child(
        text(label.to_owned())
            .font(LABEL)
            .color(p.ink)
            .grow(1.0)
            .shrink()
            .truncate(),
    )
}

/// A row that switches something on and off.
pub fn toggle(key: &'static str, label: &str, on: bool, p: Paint) -> El {
    let knob = el()
        .size(22.0, 22.0)
        .radius(11.0)
        .fill(if on { p.sheet } else { p.ink.alpha(0.6) });
    let track = row()
        .size(48.0, 28.0)
        .radius(14.0)
        .center_y()
        .px(3.0)
        .fill(p.ink.alpha(if on { 0.8 } else { 0.12 }));
    let track = if on {
        track.child(el().grow(1.0)).child(knob)
    } else {
        track.child(knob)
    };
    setting(label, p)
        .key(key)
        .role("switch")
        .checked(on)
        .label(label.to_owned())
        .child(track)
}

/// A slider from 0 to 1, with `marks` along it. `moved` hears each new value, and whether the
/// finger has let go.
pub fn slider(
    key: &'static str,
    label: &str,
    value: f32,
    width: f32,
    marks: &[f32],
    p: Paint,
    moved: impl Fn(&mut State, f32, bool, &mut Tx) + 'static,
) -> El {
    const KNOB: f32 = 22.0;
    let run = width - KNOB;
    let at = value.clamp(0.0, 1.0) * run;
    let mut track = el()
        .key(key)
        .size(width, 48.0)
        .role("slider")
        .label(label.to_owned())
        .a11y_value(format!("{:.0}%", value * 100.0))
        .on_drag(move |s: &mut State, d: &mut Drag, tx: &mut Tx| {
            if d.cancelled() {
                return;
            }
            let v = ((d.x - KNOB / 2.0) / run.max(1.0)).clamp(0.0, 1.0);
            moved(s, v, d.phase == Phase::Up, tx);
        })
        .child(
            el().absolute(KNOB / 2.0, 22.0)
                .size(run, 4.0)
                .radius(2.0)
                .fill(p.ink.alpha(0.14)),
        )
        .child(
            el().absolute(KNOB / 2.0, 22.0)
                .size(at.max(0.1), 4.0)
                .radius(2.0)
                .fill(p.ink.alpha(0.5)),
        );
    for (i, mark) in marks.iter().enumerate() {
        track = track.child(
            el().key(format!("{key}-mark-{i}"))
                .absolute(KNOB / 2.0 + mark * run - 0.75, 18.0)
                .size(1.5, 12.0)
                .fill(p.ink.alpha(0.35)),
        );
    }
    track.child(
        el().absolute(at, 13.0)
            .size(KNOB, KNOB)
            .radius(KNOB / 2.0)
            .fill(p.ink),
    )
}

/// A titled group of controls.
pub fn group(label: &str, p: Paint) -> El {
    col().w_full().gap(4.0).child(heading(label, p))
}

/// A hairline between groups.
pub fn line(p: Paint) -> El {
    el().w_full().h(1.0).fill(p.ink.alpha(0.1))
}
