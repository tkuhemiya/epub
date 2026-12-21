//! The reading activity screen: a GitHub-style year of reading days, with the numbers above it
//! (DoD P1, P2, P3). One square a day, shaded by your own quartiles; tap or drag across the year
//! to read a day's minutes, pages and books.

use folio_core::{History, Shade, ShadeScale, weekday};
use rune::tok::TextStyle;
use rune::{BackGestureEvent, Color, Cx, Drag, El, Icon, LocalTime, Tx, col, el, icon, row, text};

use crate::State;
use crate::style::{BODY, CAPTION, HEADLINE, STAT, color};

/// Columns on the chart: a year of weeks, the current one last, drawn as two half-year rows so
/// a square is big enough to see and touch on a phone.
const WEEKS: i64 = 53;
const PER_ROW: i64 = 27;
const GAP: f32 = 2.0;
const SIDE: f32 = 20.0;
/// Room for month names above each half-year, and between the halves.
const LABEL: f32 = 18.0;
const BETWEEN: f32 = 14.0;

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// The open activity screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    pub history: History,
    /// The day being read off the chart, as days since 1970-01-01.
    pub selected: Option<i64>,
    /// The same thresholds for everyone, instead of your own quartiles (P2).
    pub fixed: bool,
}

impl Activity {
    /// The day drawn in column `week`, row `dow` (0 Sunday). The last column holds this week.
    #[must_use]
    pub fn day_at(&self, week: i64, dow: i64) -> i64 {
        let today = self.history.today;
        today - weekday(today) - (WEEKS - 1 - week) * 7 + dow
    }

    /// Whether `day` is on the chart: within the past year and not after today.
    #[must_use]
    pub fn shows(&self, day: i64) -> bool {
        day >= self.history.first_day() && day <= self.history.today
    }

    /// What the line under the chart says (P1): the day, its minutes, pages and books.
    #[must_use]
    pub fn detail(&self) -> String {
        let Some(day) = self.selected else {
            return String::new();
        };
        let date = date_label(day);
        match self.history.day(day).filter(|d| d.active_secs > 0) {
            None => format!("{date} · No reading"),
            Some(d) => {
                let pages = if d.pages == 1 { "page" } else { "pages" };
                format!(
                    "{date} · {} · {} {pages} · {}",
                    minutes_label(d.minutes()),
                    d.pages,
                    d.titles.join(", ")
                )
            }
        }
    }
}

/// "Tue 3 Dec 2026".
fn date_label(day: i64) -> String {
    let t = LocalTime::at_offset(day * 86_400_000, 0);
    let wd = usize::try_from(weekday(day)).unwrap_or(0);
    let month = MONTHS[(t.month as usize).saturating_sub(1) % 12];
    format!("{} {} {month} {}", WEEKDAYS[wd], t.day, t.year)
}

fn minutes_label(m: u32) -> String {
    if m < 60 {
        format!("{m} min")
    } else {
        format!("{} h {} min", m / 60, m % 60)
    }
}

fn days_label(n: u32) -> String {
    if n == 1 {
        "1 day".to_owned()
    } else {
        format!("{n} days")
    }
}

/// Ink at five strengths, so the chart works in every theme, OLED black included.
fn shade_color(ink: Color, shade: Shade) -> Color {
    ink.alpha(match shade {
        Shade::None => 0.07,
        Shade::Low => 0.24,
        Shade::Medium => 0.44,
        Shade::High => 0.66,
        Shade::Top => 0.9,
    })
}

/// A week or weekday index as a coordinate. They are under 60, so they fit an `i16` exactly.
fn at(i: i64) -> f32 {
    f32::from(i16::try_from(i).unwrap_or(0))
}

pub fn view(s: &State, a: &Activity, cx: &mut Cx<State>) -> El {
    let palette = s.look.theme.palette(cx.system_dark());
    let ink = color(palette.text);
    let muted = color(palette.muted);
    let (width, _) = cx.window_size();
    let [top, right, bottom, left] = cx.safe_area();
    let inner = width - left - right - 2.0 * SIDE;
    let step = inner / at(PER_ROW);

    col()
        .key("activity")
        .w_full()
        .h_full()
        .fill(color(palette.page))
        .pt(top + 20.0)
        .pb(bottom + 20.0)
        .pl(left + SIDE)
        .pr(right + SIDE)
        .gap(22.0)
        .on_back_gesture(|s: &mut State, ev, _| {
            if ev == BackGestureEvent::Committed {
                s.activity = None;
            }
            true
        })
        .child(header(ink, s.book.is_some()))
        .child(stats(a, inner, ink, muted))
        .child(grid(a, step, ink, muted))
        .child(legend(ink, muted))
        .child(detail(a, inner, ink, muted))
}

static ARROW_BACK: Icon = Icon {
    name: "folio-arrow-back",
    view: 24.0,
    body: r#"<path d="M19 12H5M12 19l-7-7 7-7" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

fn header(ink: Color, reading: bool) -> El {
    let label = if reading { "Back to reading" } else { "Back" };
    row()
        .w_full()
        .center_y()
        .gap(12.0)
        .child(
            row()
                .key("activity-done")
                .size(48.0, 48.0)
                .center()
                .radius(24.0)
                .fill(ink.alpha(0.08))
                .role("button")
                .label(label)
                .child(icon(&ARROW_BACK, 24.0).color(ink))
                .on_press(|s: &mut State| s.activity = None),
        )
        .child(
            text("Reading activity")
                .key("activity-title")
                .font(HEADLINE)
                .color(ink)
                .grow(1.0)
                .shrink()
                .wrap(),
        )
}

/// The numbers above the chart (P3), two by two.
fn stats(a: &Activity, inner: f32, ink: Color, muted: Color) -> El {
    let summary = a.history.summary();
    let half = (inner - 16.0) / 2.0;
    let stat = |key: &str, value: String, label: &str| {
        col()
            .key(key.to_owned())
            .w(half)
            .gap(4.0)
            .child(text(value).font(STAT).color(ink))
            .child(text(label.to_owned()).font(CAPTION).color(muted))
    };
    col()
        .gap(16.0)
        .child(
            row()
                .gap(16.0)
                .child(stat(
                    "stat-year",
                    minutes_label(summary.year_minutes),
                    "read this year",
                ))
                .child(stat(
                    "stat-average",
                    minutes_label(summary.daily_average),
                    "on an average day",
                )),
        )
        .child(
            row()
                .gap(16.0)
                .child(stat(
                    "stat-run",
                    days_label(summary.current_run),
                    "current run",
                ))
                .child(stat(
                    "stat-longest",
                    days_label(summary.longest_run),
                    "longest run",
                )),
        )
}

/// Top of half-year row `half` (0 the older half), below its month names.
fn row_top(half: i64, step: f32) -> f32 {
    at(half) * (LABEL + 7.0 * step + BETWEEN) + LABEL
}

/// Where week `week` is drawn: its column and the top of its half-year row.
fn place(week: i64, step: f32) -> (f32, f32) {
    (step * at(week % PER_ROW), row_top(week / PER_ROW, step))
}

/// One square a day (P1), shaded by your own quartiles (P2), with month names over each
/// half-year. Tap or drag across it to read a day.
fn grid(a: &Activity, step: f32, ink: Color, muted: Color) -> El {
    let cell = (step - GAP).max(1.0);
    let scale = if a.fixed {
        ShadeScale::FIXED
    } else {
        a.history.scale()
    };
    let height = row_top(1, step) + 7.0 * step;
    let mut grid = el()
        .key("year-grid")
        .size(step * at(PER_ROW), height)
        .on_drag(move |s: &mut State, d: &mut Drag, _tx: &mut Tx| {
            let Some(a) = &mut s.activity else { return };
            let half = i64::from(d.y >= row_top(1, step) - LABEL - BETWEEN / 2.0);
            // The last column and row starting at or before the pointer.
            let y = d.y - row_top(half, step);
            let column = (0..PER_ROW).rfind(|&c| at(c) * step <= d.x).unwrap_or(0);
            let dow = (0..7).rfind(|&r| at(r) * step <= y).unwrap_or(0);
            let day = a.day_at((half * PER_ROW + column).min(WEEKS - 1), dow);
            if a.shows(day) {
                a.selected = Some(day);
            }
        });
    let labels = month_labels(a);
    for week in 0..WEEKS {
        let (x, y) = place(week, step);
        if let Some(&(_, month)) = labels.iter().find(|(w, _)| *w == week) {
            let name = MONTHS[(month as usize).saturating_sub(1) % 12];
            grid = grid.child(
                text(name)
                    .font(TextStyle {
                        size: 11.0,
                        ..CAPTION
                    })
                    .color(muted)
                    .absolute(x, y - LABEL),
            );
        }
        for dow in 0..7 {
            let day = a.day_at(week, dow);
            if !a.shows(day) {
                continue;
            }
            let minutes = a.history.day(day).map_or(0, folio_core::Day::minutes);
            let mut square = el()
                .key(format!("day-{day}"))
                .absolute(x, y + step * at(dow))
                .size(cell, cell)
                .radius(2.5)
                .fill(shade_color(ink, scale.shade(minutes)));
            if a.selected == Some(day) {
                square = square.border(1.5, ink);
            }
            grid = grid.child(square);
        }
    }
    grid
}

/// Month names to draw, as (week, month): where each month starts in a row, and each row's first
/// column. A name is dropped when the next one in its row follows within three columns, so
/// names never collide, and none sits in a row's last two columns.
fn month_labels(a: &Activity) -> Vec<(i64, u32)> {
    let mut starts: Vec<(i64, u32)> = Vec::new();
    let mut previous = 0;
    for week in 0..WEEKS {
        let first = a.day_at(week, 0).max(a.history.first_day());
        let month = LocalTime::at_offset(first * 86_400_000, 0).month;
        if week % PER_ROW == 0 || month != previous {
            starts.push((week, month));
        }
        previous = month;
    }
    let row = |w: i64| w / PER_ROW;
    starts
        .iter()
        .enumerate()
        .filter(|&(i, &(week, _))| {
            let crowded = starts
                .get(i + 1)
                .is_some_and(|&(next, _)| row(next) == row(week) && next - week < 3);
            !crowded && week % PER_ROW < PER_ROW - 2
        })
        .map(|(_, &label)| label)
        .collect()
}

fn legend(ink: Color, muted: Color) -> El {
    let mut legend = row()
        .gap(3.0)
        .center_y()
        .child(text("Less").font(CAPTION).color(muted).mr(4.0));
    for shade in [
        Shade::None,
        Shade::Low,
        Shade::Medium,
        Shade::High,
        Shade::Top,
    ] {
        legend = legend.child(
            el().size(11.0, 11.0)
                .radius(2.5)
                .fill(shade_color(ink, shade)),
        );
    }
    legend.child(text("More").font(CAPTION).color(muted).ml(4.0))
}

/// The selected day, under the chart (P1).
fn detail(a: &Activity, inner: f32, ink: Color, muted: Color) -> El {
    if a.selected.is_none() {
        return col().key("day-detail").w(inner);
    }
    let line = a.detail();
    let (date, rest) = line.split_once(" · ").unwrap_or((line.as_str(), ""));
    let mut c = col().key("day-detail").w(inner).gap(10.0).child(
        text(date.to_owned())
            .font(TextStyle::new(BODY.size, 600.0))
            .color(ink),
    );
    if !rest.is_empty() {
        c = c.child(
            text(rest.to_owned())
                .w(inner)
                .font(BODY)
                .color(muted)
                .wrap(),
        );
    }
    c
}
