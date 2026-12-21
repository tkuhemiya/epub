//! The settings every book shares: touch and keys (DoD I1, I2, I5), silence (A2, A3), the chart
//! (P2), and taking your data out or putting it back (H3, R6, L10).

use folio_core::{Controls, Orientation, Quiet, Settings};
use rune::{El, Tx, col, row, text};

use crate::sheets::SIDE;
use crate::state::State;
use crate::style::CAPTION;
use crate::widgets::{LABEL, Paint, action, choice, group, line, stepper, toggle};
use crate::{Export, Import, files};

type Flip = fn(&mut Settings);

fn switches(rows: &[(&'static str, &str, bool, Flip)], p: Paint) -> El {
    let mut list = col().w_full();
    for &(key, label, on, flip) in rows {
        list = list.child(toggle(key, label, on, p).on_press(move |s: &mut State| s.adjust(flip)));
    }
    list
}

pub fn view(s: &State, p: Paint) -> El {
    col()
        .px(SIDE)
        .pb(8.0)
        .gap(12.0)
        .child(touch(&s.prefs.controls, p))
        .child(line(p))
        .child(silence(s.prefs.quiet, p))
        .child(line(p))
        .child(group("Reading activity", p).child(switches(
            &[(
                "fixed-shades",
                "Same shades for everyone",
                s.prefs.fixed_shades,
                |p| p.fixed_shades = !p.fixed_shades,
            )],
            p,
        )))
        .child(line(p))
        .child(data(s, p))
}

fn touch(c: &Controls, p: Paint) -> El {
    let mut rotation = row().w_full().gap(8.0);
    for (key, label, orientation) in [
        ("orientation-free", "Follow the phone", Orientation::Free),
        ("orientation-portrait", "Upright", Orientation::Portrait),
        ("orientation-landscape", "Sideways", Orientation::Landscape),
    ] {
        rotation = rotation.child(
            choice(key, label, c.orientation == orientation, p)
                .on_press(move |s: &mut State| s.adjust(|p| p.controls.orientation = orientation)),
        );
    }
    group("Turning pages", p)
        .child(stepper(
            "back-share",
            "Width of the back zone",
            format!("{:.0}%", c.back_share * 100.0),
            p,
            |s, by| {
                s.adjust(|p| {
                    let (lo, hi) = Controls::BACK_RANGE;
                    p.controls.back_share = (p.controls.back_share + by * 0.05).clamp(lo, hi);
                });
            },
        ))
        .child(switches(
            &[
                (
                    "mirrored",
                    "Left-handed: back on the right",
                    c.mirrored,
                    |p| {
                        p.controls.mirrored = !p.controls.mirrored;
                    },
                ),
                (
                    "volume-keys",
                    "Volume keys turn pages",
                    c.volume_keys,
                    |p| {
                        p.controls.volume_keys = !p.controls.volume_keys;
                    },
                ),
                (
                    "volume-inverted",
                    "Volume up goes forward",
                    c.volume_inverted,
                    |p| p.controls.volume_inverted = !p.controls.volume_inverted,
                ),
                (
                    "show-progress",
                    "Progress line under the page",
                    c.show_progress,
                    |p| p.controls.show_progress = !p.controls.show_progress,
                ),
            ],
            p,
        ))
        .child(group("Rotation", p).child(rotation))
}

fn silence(q: Quiet, p: Paint) -> El {
    group("Silence notifications while reading", p)
        .child(switches(
            &[
                ("quiet-always", "Every time a book is open", q.always, |p| {
                    p.quiet.always = !p.quiet.always;
                    p.quiet.on = p.quiet.always;
                }),
                (
                    "quiet-starred",
                    "Let starred contacts through",
                    q.starred,
                    |p| p.quiet.starred = !p.quiet.starred,
                ),
                ("quiet-alarms", "Let alarms through", q.alarms, |p| {
                    p.quiet.alarms = !p.quiet.alarms;
                }),
            ],
            p,
        ))
        .child(
            text("Do Not Disturb goes back to how it was when you leave the book or the app.")
                .font(CAPTION)
                .color(p.muted)
                .wrap()
                .w_full(),
        )
}

fn data(s: &State, p: Paint) -> El {
    let save = |key, label, what| {
        action(key, label, p).on_press(move |s: &mut State, tx: &mut Tx| files::save(s, what, tx))
    };
    let buttons = || row().w_full().gap(8.0);
    let delete = if s.confirm_delete {
        col()
            .w_full()
            .gap(8.0)
            .child(
                text("Delete every page and minute logged? This can’t be undone.")
                    .font(LABEL)
                    .color(p.ink)
                    .wrap()
                    .w_full(),
            )
            .child(
                buttons()
                    .child(
                        action("delete-log-no", "Keep it", p)
                            .on_press(|s: &mut State| s.confirm_delete = false),
                    )
                    .child(action("delete-log-yes", "Delete", p).on_press(State::delete_log)),
            )
    } else {
        buttons().child(
            action("delete-log", "Delete the reading log", p)
                .on_press(|s: &mut State| s.confirm_delete = true),
        )
    };
    group("Your data", p)
        .gap(8.0)
        .child(
            buttons()
                .child(save("backup", "Back up everything", Export::Backup))
                .child(
                    action("restore", "Restore", p)
                        .on_press(|_: &mut State, tx: &mut Tx| files::take(Import::Backup, tx)),
                ),
        )
        .child(
            buttons()
                .child(save("log-csv", "Reading log as CSV", Export::LogCsv))
                .child(save("log-json", "As JSON", Export::LogJson)),
        )
        .child(delete)
}
