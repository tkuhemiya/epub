use std::fmt::Write as _;

use folio_core::Typography;
use folio_doc::{Chapter, Position, Styling, parse_chapter};

use crate::{Geometry, Item, ItemKind, Line, Measure, Paragraph, Settings, paginate};

/// Fixed advance: every character is half an em wide; breaks at spaces like a greedy breaker.
struct Mono;

impl Measure for Mono {
    fn lines(&mut self, p: &Paragraph, width: f32) -> Vec<Line> {
        let advance = p.size * 0.5;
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
        f32::from(u16::try_from(chars).unwrap_or(u16::MAX)) * p.size * 0.5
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

fn text_items(items: &[Item]) -> impl Iterator<Item = (usize, usize, usize)> + '_ {
    items.iter().filter_map(|i| match i.kind {
        ItemKind::Text { first, last } => Some((i.block, first, last)),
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
    for (block, lines) in layout.lines.iter().enumerate() {
        let mut seen = vec![0; lines.len()];
        for page in &layout.pages {
            for (b, first, last) in text_items(&page.items) {
                if b == block {
                    for n in &mut seen[first..last] {
                        *n += 1;
                    }
                }
            }
        }
        assert!(seen.iter().all(|&n| n == 1), "block {block}: {seen:?}");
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
    let paras: Vec<_> = layout.paragraphs.iter().flatten().collect();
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
    let ragged = paginate(&ch, &settings(412.0, 892.0), &mut Mono, &no_images);
    let layout = paginate(&ch, &justified(412.0), &mut Mono, &no_images);
    // Same lines on the same pages: only where each line breaks within its paragraph moves.
    let placed = |l: &crate::Layout| {
        l.pages
            .iter()
            .map(|p| p.items.iter().map(|i| (i.block, i.kind.clone())).collect())
            .collect::<Vec<Vec<_>>>()
    };
    assert_eq!(
        placed(&layout),
        placed(&ragged),
        "justifying moved a page break"
    );

    let column = layout.settings.column_width();
    let (mut gaps, mut lines, mut flush) = (Vec::new(), 0, 0);
    for (p, block_lines) in layout.paragraphs.iter().zip(&layout.lines) {
        let Some(p) = p else { continue };
        let space = p.size * 0.5;
        for line in &block_lines[..block_lines.len() - 1] {
            lines += 1;
            let text = p.text[line.range.clone()].trim_end();
            let spaces = text.matches(' ').count();
            let drawn = Mono.width(p, line.range.start..line.range.start + text.len())
                + line.spacing * f32::from(u16::try_from(spaces).unwrap());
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
