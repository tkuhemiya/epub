use std::fmt::Write as _;

use folio_core::{Formatting, Typography};
use folio_doc::{Chapter, Position, Styling, parse_chapter};

use crate::{English, Geometry, Item, ItemKind, Line, Measure, Paragraph, Settings, paginate};

/// Fixed advance: every character is half an em wide; breaks at spaces like a greedy breaker.
struct Mono;

impl Measure for Mono {
    fn lines(&mut self, p: &Paragraph, width: f32) -> Vec<Line> {
        let advance = p.size * 0.5 + p.letter_spacing;
        let mut per_line = 1_u16;
        while f32::from(per_line + 1) * advance <= width {
            per_line += 1;
        }
        let mut lines = Vec::new();
        let mut start = 0;
        let text = &p.text;
        let mut y = 0.0;
        while start < text.len() {
            let mut end = start;
            let mut last_space = None;
            let mut count = 0_u16;
            for (i, ch) in text[start..].char_indices() {
                if ch == '\n' {
                    end = start + i;
                    last_space = None;
                    break;
                }
                count += 1;
                if count > per_line {
                    break;
                }
                if ch == ' ' {
                    last_space = Some(start + i + 1);
                }
                end = start + i + ch.len_utf8();
            }
            if end < text.len()
                && !text[end..].starts_with('\n')
                && let Some(s) = last_space
            {
                end = s;
            }
            lines.push(Line {
                range: start..end,
                top: y,
                bottom: y + p.line_height,
                spacing: 0.0,
                tracking: 0.0,
                hyphen: false,
            });
            y += p.line_height;
            start = if text[end..].starts_with('\n') {
                end + 1
            } else {
                end
            };
        }
        lines
    }

    fn width(&mut self, p: &Paragraph, range: std::ops::Range<usize>) -> f32 {
        let chars = p.text.get(range).map_or(0, |s| s.chars().count());
        f32::from(u16::try_from(chars).unwrap_or(u16::MAX)) * (p.size * 0.5 + p.letter_spacing)
    }

    fn hyphen(&mut self, p: &Paragraph) -> f32 {
        p.size * 0.5
    }
}

fn settings(width: f32, height: f32) -> Settings {
    Settings {
        geometry: Geometry {
            width,
            height,
            inset_top: 0.0,
            inset_bottom: 0.0,
        },
        typography: Typography::default(),
        font_size: 16.0,
        char_width: 0.0,
        formatting: Formatting::Mine,
        scroll: false,
        language: Some(English::American),
    }
}

fn chapter(paragraphs: usize) -> Chapter {
    let body = (0..paragraphs).fold(String::new(), |mut out, i| {
        write!(out, "<p>Paragraph {i} has a handful of ordinary words in it so that it wraps over several lines of the page.</p>").unwrap();
        out
    });
    let xhtml = format!(
        r#"<html xmlns="http://www.w3.org/1999/xhtml"><body><h2>One</h2>{body}</body></html>"#
    );
    parse_chapter(&xhtml, "c.xhtml", Styling::Publisher, &mut |_| None).unwrap()
}

fn no_images(_: &str) -> Option<(f32, f32)> {
    None
}

/// Each text item as its run and lines.
fn text_items(items: &[Item]) -> impl Iterator<Item = (usize, usize, usize)> + '_ {
    items.iter().filter_map(|i| match i.kind {
        ItemKind::Text { run, first, last } => Some((run, first, last)),
        _ => None,
    })
}

#[test]
fn every_line_lands_on_exactly_one_page_and_fits() {
    // DoD N1
    let ch = chapter(40);
    let s = settings(412.0, 892.0);
    let layout = paginate(&ch, &s, &mut Mono, &no_images);
    assert!(layout.pages.len() > 2);
    for (index, run) in layout.runs.iter().enumerate() {
        let mut seen = vec![0; run.lines.len()];
        for page in &layout.pages {
            for (b, first, last) in text_items(&page.items) {
                if b == index {
                    for n in &mut seen[first..last] {
                        *n += 1;
                    }
                }
            }
        }
        assert!(seen.iter().all(|&n| n == 1), "run {index}: {seen:?}");
    }
    for page in &layout.pages {
        let bottom = page.items.last().map_or(0.0, |i| i.y + i.height);
        assert!(bottom <= s.column_height() + 0.01, "overflow: {bottom}");
    }
}

#[test]
fn positions_map_back_to_the_same_page_after_a_relayout() {
    // DoD N3: record a position, lay out in landscape, come back: same page.
    let ch = chapter(60);
    let portrait = settings(412.0, 892.0);
    let landscape = settings(892.0, 412.0);
    let first = paginate(&ch, &portrait, &mut Mono, &no_images);
    for page in [1, first.pages.len() / 2, first.pages.len() - 1] {
        let pos = first.pages[page].start;
        let _ = paginate(&ch, &landscape, &mut Mono, &no_images).page_of(pos);
        let again = paginate(&ch, &portrait, &mut Mono, &no_images);
        assert_eq!(again, first);
        assert_eq!(again.page_of(pos), page);
    }
}

#[test]
fn a_position_inside_a_page_finds_that_page() {
    let ch = chapter(30);
    let layout = paginate(&ch, &settings(412.0, 600.0), &mut Mono, &no_images);
    let p = &layout.pages[2];
    let inside = Position {
        block: p.start.block,
        byte: p.start.byte + 3,
    };
    assert_eq!(layout.page_of(inside), 2);
    assert_eq!(layout.page_of(Position::default()), 0);
}

#[test]
fn headings_stay_with_their_text_and_first_lines_are_not_orphaned() {
    let mut body = String::new();
    for i in 0..30 {
        write!(
            body,
            "<h3>Section {i}</h3><p>Words words words words words words words words words words words words words words words words words words.</p>"
        ).unwrap();
    }
    let xhtml = format!(r#"<html xmlns="http://www.w3.org/1999/xhtml"><body>{body}</body></html>"#);
    let ch = parse_chapter(&xhtml, "c.xhtml", Styling::Publisher, &mut |_| None).unwrap();
    let layout = paginate(&ch, &settings(412.0, 500.0), &mut Mono, &no_images);
    for page in &layout.pages {
        let last = page.items.last().unwrap();
        assert!(
            !matches!(
                ch.blocks[last.block].style.role,
                folio_doc::BlockRole::Heading(_)
            ),
            "heading at page bottom"
        );
    }
}

#[test]
fn body_paragraphs_take_the_reader_indent_except_after_headings() {
    // DoD T9, T14
    let ch = chapter(3);
    let layout = paginate(&ch, &settings(412.0, 892.0), &mut Mono, &no_images);
    let paras: Vec<_> = layout.runs.iter().map(|r| &r.paragraph).collect();
    assert_eq!(
        paras[1].prefix, 0,
        "first paragraph after a heading has no indent"
    );
    assert!(paras[2].prefix > 0);
    assert!(paras[2].text.starts_with('\u{2003}'));
}

#[test]
fn page_breaks_start_a_new_page() {
    let xhtml = r#"<html xmlns="http://www.w3.org/1999/xhtml"><body><p>A</p><p style="page-break-before: always">B</p></body></html>"#;
    let ch = parse_chapter(xhtml, "c.xhtml", Styling::Publisher, &mut |_| None).unwrap();
    let layout = paginate(&ch, &settings(412.0, 892.0), &mut Mono, &no_images);
    assert_eq!(layout.pages.len(), 2);
}

#[test]
fn fragments_break_where_measured_and_keep_runs() {
    let xhtml = r#"<html xmlns="http://www.w3.org/1999/xhtml"><body><p>alpha beta <i>gamma delta</i> epsilon zeta eta theta iota kappa lambda mu</p></body></html>"#;
    let ch = parse_chapter(xhtml, "c.xhtml", Styling::Publisher, &mut |_| None).unwrap();
    let layout = paginate(&ch, &settings(200.0, 892.0), &mut Mono, &no_images);
    let item = &layout.pages[0].items[0];
    let (_, fragment) = layout.fragment(item).unwrap();
    let (text, spans) = (fragment.text, fragment.spans);
    assert!(text.contains('\n'));
    let italic: Vec<&str> = spans
        .iter()
        .filter(|s| s.style.italic)
        .map(|s| text[s.range.clone()].trim())
        .collect();
    assert_eq!(
        italic.join(" ").split_whitespace().collect::<Vec<_>>(),
        ["gamma", "delta"]
    );
}

fn justified(width: f32) -> Settings {
    let mut s = settings(width, 892.0);
    s.typography.align = folio_core::Align::Justify;
    s
}

// DoD T7: justified lines end flush, their spaces stay within 2x a normal space at the 95th
// percentile, and the pages still map back from their starts (N3).
#[test]
fn justified_lines_fill_the_column_with_even_spaces() {
    let mut body = String::new();
    for i in 0..40 {
        write!(
            body,
            "<p>Paragraph {i} has words of many lengths, short and considerably longer ones, \
             so the breaker must choose where each line ends to keep its spaces even.</p>"
        )
        .unwrap();
    }
    let xhtml = format!(r#"<html xmlns="http://www.w3.org/1999/xhtml"><body>{body}</body></html>"#);
    let ch = parse_chapter(&xhtml, "c.xhtml", Styling::Publisher, &mut |_| None).unwrap();
    let layout = paginate(&ch, &justified(412.0), &mut Mono, &no_images);

    let column = layout.settings.column_width();
    let (mut gaps, mut lines, mut flush) = (Vec::new(), 0, 0);
    for run in &layout.runs {
        let (p, block_lines) = (&run.paragraph, &run.lines);
        let space = p.size * 0.5;
        for line in &block_lines[..block_lines.len() - 1] {
            lines += 1;
            let text = p.text[line.range.clone()].trim_end();
            let spaces = text.matches(' ').count();
            let drawn = Mono.width(p, line.range.start..line.range.start + text.len())
                + p.added(line, line.range.start + text.len())
                + if line.hyphen { Mono.hyphen(p) } else { 0.0 };
            if (drawn - column).abs() < 0.5 {
                flush += 1;
            }
            gaps.extend(std::iter::repeat_n((space + line.spacing) / space, spaces));
        }
    }
    assert!(
        flush * 10 >= lines * 9,
        "only {flush} of {lines} lines end flush"
    );
    gaps.sort_by(f32::total_cmp);
    let p95 = gaps[gaps.len() * 95 / 100];
    assert!(p95 <= 2.0, "95th percentile space is {p95:.2}x normal");
}

// DoD N3: a page that begins with a heading carried over from the page before starts at that
// heading, so every page's start is in order and a saved position finds its page.
#[test]
fn a_page_starting_with_a_carried_heading_starts_at_the_heading() {
    let mut body = String::new();
    for i in 0..30 {
        write!(
            body,
            "<h2>Part {i}</h2><p>{}</p>",
            "word ".repeat(40 + i * 7)
        )
        .unwrap();
    }
    let xhtml = format!(r#"<html xmlns="http://www.w3.org/1999/xhtml"><body>{body}</body></html>"#);
    let ch = parse_chapter(&xhtml, "c.xhtml", Styling::Publisher, &mut |_| None).unwrap();
    let layout = paginate(&ch, &settings(412.0, 892.0), &mut Mono, &no_images);
    assert!(layout.pages.len() > 3);
    for (n, page) in layout.pages.iter().enumerate() {
        let first = &page.items[0];
        assert_eq!(
            page.start.block, first.block,
            "page {n} starts at the wrong block"
        );
        assert_eq!(
            layout.page_of(page.start),
            n,
            "page {n}'s start finds another page"
        );
    }
}

fn from_body(body: &str, css: &str) -> Chapter {
    let xhtml = format!(
        r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><style>{css}</style></head><body>{body}</body></html>"#
    );
    parse_chapter(&xhtml, "c.xhtml", Styling::Publisher, &mut |_| None).unwrap()
}

const LONG: &str = "The extraordinary circumstances surrounding Elizabeth's correspondence \
    necessitated considerable understanding, notwithstanding the unquestionable determination \
    of everybody concerned to misunderstand communications immediately after receiving them.";

// DoD T8, T7: a narrow justified column hyphenates from the dictionary, draws the hyphen, and
// loses no text; ragged text and books in other languages keep their words whole.
#[test]
fn justified_text_hyphenates_and_ragged_text_does_not() {
    let ch = from_body(&format!("<p>{LONG}</p>"), "");
    let mut s = justified(230.0);
    let layout = paginate(&ch, &s, &mut Mono, &no_images);
    let run = &layout.runs[0];
    let hyphens: Vec<_> = run.lines.iter().filter(|l| l.hyphen).collect();
    assert_ne!(hyphens.len(), 0);
    for l in &hyphens {
        let word = run.paragraph.text[..l.range.end]
            .rsplit(' ')
            .next()
            .unwrap();
        let whole = &run.paragraph.text[l.range.end - word.len()..];
        let whole = whole.split(' ').next().unwrap();
        assert!(
            English::American.breaks(whole).contains(&word.len()),
            "{whole} broke after {word}"
        );
    }
    let joined: String = run
        .lines
        .iter()
        .map(|l| &run.paragraph.text[l.range.clone()])
        .collect();
    assert_eq!(joined, run.paragraph.text);
    let (_, fragment) = layout.fragment(&layout.pages[0].items[0]).unwrap();
    assert_eq!(fragment.text.matches("-\n").count(), hyphens.len());
    assert_eq!(
        fragment.spans.last().unwrap().range.end,
        fragment.text.len()
    );

    s.language = None;
    let french = paginate(&ch, &s, &mut Mono, &no_images);
    assert!(french.runs[0].lines.iter().all(|l| !l.hyphen));
    let ragged = paginate(&ch, &settings(230.0, 892.0), &mut Mono, &no_images);
    assert!(ragged.runs[0].lines.iter().all(|l| !l.hyphen));
}

// DoD T5: in landscape the column stops at 75 characters and sits in the middle.
#[test]
fn lines_hold_at_most_75_characters() {
    let ch = chapter(12);
    for (width, size) in [(892.0, 16.0), (892.0, 13.0), (412.0, 13.0), (1400.0, 40.0)] {
        let mut s = settings(width, 412.0);
        s.font_size = size;
        s.char_width = size * 0.5;
        let layout = paginate(&ch, &s, &mut Mono, &no_images);
        for run in &layout.runs {
            for l in &run.lines {
                let chars = run.paragraph.text[l.range.clone()]
                    .trim_end()
                    .chars()
                    .count();
                assert!(chars <= 75, "{chars} characters at {width}");
            }
        }
        let used = s.column_width() + 2.0 * s.side_margin();
        assert!((used - width).abs() < 0.01, "the column isn't centred");
    }
}

// DoD T6: WCAG 1.4.12's spacing (0.12 em letters, 0.16 em words) lays out with nothing lost and
// no line past the column.
#[test]
fn wide_letter_and_word_spacing_still_fits() {
    let ch = chapter(6);
    let mut s = settings(412.0, 892.0);
    s.typography = s
        .typography
        .with_letter_spacing(0.12)
        .with_word_spacing(0.3);
    let layout = paginate(&ch, &s, &mut Mono, &no_images);
    for run in layout.runs.iter().skip(1) {
        let p = &run.paragraph;
        for l in &run.lines {
            let text = p.text[l.range.clone()].trim_end();
            assert!((l.spacing - 0.18 * 16.0).abs() < 0.01);
            let spaces = f32::from(u16::try_from(text.matches(' ').count()).unwrap());
            let drawn = Mono.width(p, l.range.start..l.range.start + text.len());
            assert!(drawn + spaces * l.spacing <= s.column_width() + 0.01);
        }
        let joined: String = run.lines.iter().map(|l| &p.text[l.range.clone()]).collect();
        assert_eq!(joined, p.text);
    }
}

// DoD L2: text runs beside a floated picture, then below it at full width, losing nothing.
#[test]
fn text_runs_beside_a_floated_picture() {
    let body = format!(
        r#"<img src="a.png" alt="" class="f"/><p>{}</p><p>After.</p>"#,
        LONG.repeat(3)
    );
    let ch = from_body(&body, ".f { float: left; width: 40% }");
    let s = settings(412.0, 892.0);
    let layout = paginate(&ch, &s, &mut Mono, &|_| Some((200.0, 200.0)));
    let items = &layout.pages[0].items;
    assert!(matches!(items[0].kind, ItemKind::Image { .. }));
    let picture = &items[0];
    assert!((picture.width - s.column_width() * 0.4).abs() < 0.5);
    let (beside, below) = (&items[1], &items[2]);
    assert!(beside.x >= picture.x + picture.width);
    assert!(beside.y < picture.y + picture.height);
    assert!(below.y >= picture.y + picture.height && below.x == 0.0);
    let text: String = layout.runs[..2]
        .iter()
        .flat_map(|r| {
            let p = &r.paragraph.text;
            r.lines.iter().map(move |l| &p[l.range.clone()])
        })
        .collect();
    assert_eq!(text.trim_start(), ch.blocks[1].text().unwrap());
    let split = layout.runs[1].position(0);
    assert_eq!(split.block, 1);
    assert!(ch.blocks[1].text().unwrap()[split.byte..].starts_with(&layout.runs[1].paragraph.text));
}

// DoD L1: table cells sit side by side on one grid; a table too wide for the page stacks.
#[test]
fn table_cells_sit_side_by_side_or_stack() {
    let row = "<tr><td>Tea</td><td>Four pence the ounce</td><td>Common</td></tr>";
    let ch = from_body(&format!("<table>{}</table>", row.repeat(3)), "");
    let layout = paginate(&ch, &settings(412.0, 892.0), &mut Mono, &no_images);
    let items = &layout.pages[0].items;
    assert_eq!(items.len(), 9);
    assert!((items[0].y - items[2].y).abs() < 0.01 && items[1].x > items[0].x + 20.0);
    assert!((items[1].x - items[4].x).abs() < 0.01, "rows share columns");
    assert!(items[3].y >= items[1].y + items[1].height);
    let narrow = paginate(&ch, &settings(120.0, 892.0), &mut Mono, &no_images);
    let items = &narrow.pages[0].items;
    assert!(items[1].y >= items[0].y + items[0].height, "cells stack");
}

// DoD L2: break-inside: avoid moves a block whole when it would fit on a page.
#[test]
fn blocks_kept_together_move_whole() {
    let body = format!(
        "<p>{LONG}</p>{}",
        format!(r#"<p class="k">{LONG}</p>"#).repeat(6)
    );
    let ch = from_body(&body, ".k { page-break-inside: avoid }");
    let layout = paginate(&ch, &settings(300.0, 500.0), &mut Mono, &no_images);
    assert!(layout.pages.len() > 2);
    for page in &layout.pages {
        for (run, first, last) in text_items(&page.items) {
            assert_eq!((first, last), (0, layout.runs[run].lines.len()));
        }
    }
}

// DoD T14: the reader's size beats the book's, even with !important; the book's own formatting
// is there when asked for.
#[test]
fn the_reader_wins_unless_publisher_formatting_is_on() {
    let css = "p { font-size: 200% !important; text-align: center !important; line-height: 2; margin: 1em 0 }";
    let ch = from_body("<p>Mine.</p><p>Yours.</p>", css);
    let mut s = settings(412.0, 892.0);
    s.typography.line_height = 1.5;
    let sized = |s: &Settings| {
        let layout = paginate(&ch, s, &mut Mono, &no_images);
        let p = layout.runs[1].paragraph.clone();
        (p.size, p.line_height, p.align, layout.pages[0].items[1].y)
    };
    let mine = sized(&s);
    s.formatting = Formatting::Publisher;
    let theirs = sized(&s);
    // Centred text keeps its place, but not its size: only the reader sets that.
    assert!((theirs.0 - 32.0).abs() < 0.01 && (theirs.1 - 64.0).abs() < 0.01);
    assert_eq!(theirs.2, folio_doc::TextAlign::Center);
    assert!(theirs.3 > mine.3);
    let plain = from_body(
        "<p>Mine.</p><p>Yours.</p>",
        "p { font-size: 200% !important }",
    );
    s.formatting = Formatting::Mine;
    let p = paginate(&plain, &s, &mut Mono, &no_images).runs[1]
        .paragraph
        .clone();
    assert!((p.size - 16.0).abs() < 0.01 && (p.line_height - 24.0).abs() < 0.01);
}

// DoD N1: continuous scroll is one page holding the whole chapter, and places in it have a
// height to scroll to.
#[test]
fn continuous_scroll_is_one_page() {
    let ch = chapter(30);
    let mut s = settings(412.0, 600.0);
    s.scroll = true;
    let layout = paginate(&ch, &s, &mut Mono, &no_images);
    assert_eq!(layout.pages.len(), 1);
    let y = |block, byte| layout.y_of(Position { block, byte }).unwrap();
    assert!(y(20, 0) > y(10, 90) && y(10, 90) > y(10, 0));
}

// DoD L2: the first line of a hanging indent starts at the edge and the rest are set in.
#[test]
fn a_hanging_indent_hangs() {
    let ch = from_body(
        &format!("<p class='h'>{LONG}</p>"),
        "p.h { margin-left: 2em; text-indent: -2em; text-align: center }",
    );
    let layout = paginate(&ch, &settings(412.0, 892.0), &mut Mono, &no_images);
    let [first, rest] = layout.pages[0].items.as_slice() else {
        panic!("{:?}", layout.pages[0].items);
    };
    assert!(first.x.abs() < 0.01 && (rest.x - 32.0).abs() < 0.01);
    assert!((rest.y - first.y - first.height).abs() < 0.01);
    let text: String = layout
        .runs
        .iter()
        .flat_map(|r| r.lines.iter().map(|l| &r.paragraph.text[l.range.clone()]))
        .collect();
    assert_eq!(text, LONG);
}

// DoD L2: small capitals inside a line are capitals set small, over the same bytes.
#[test]
fn small_capitals_are_drawn_within_a_line() {
    let ch = from_body(
        "<p>In <span>Sm\u{e9}ll</span> type</p>",
        "span { font-variant: small-caps }",
    );
    let layout = paginate(&ch, &settings(412.0, 892.0), &mut Mono, &no_images);
    let p = &layout.runs[0].paragraph;
    assert_eq!(p.text, "In SM\u{c9}LL type");
    let sizes: Vec<(&str, f32)> = p
        .spans
        .iter()
        .map(|s| (&p.text[s.range.clone()], s.style.size_em))
        .filter(|(t, _)| "SM\u{c9}LL".contains(t))
        .collect();
    assert_eq!(sizes, [("S", 1.0), ("M\u{c9}LL", 0.8)]);
}

// DoD T7: where no first line is good, a perfect second line doesn't make up for stopping after
// two words. The column holds 27 characters, which "a dark consternationally be" fills exactly.
#[test]
fn a_hopeless_justified_line_is_not_cut_short() {
    let ch = from_body(
        "<p>It was a dark consternationally be circumnavigations of the globe.</p>",
        "",
    );
    let mut s = justified(27.0 * 8.0 + 32.0);
    s.language = None;
    let layout = paginate(&ch, &s, &mut Mono, &no_images);
    let run = &layout.runs[0];
    let first = &run.paragraph.text[run.lines[0].range.clone()];
    assert_eq!(first, "It was a dark ");
}
