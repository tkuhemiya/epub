//! Drawing what the paginator placed: lines of text with their highlights, pictures and rules.

use std::rc::Rc;

use folio_doc::{Chapter, Position, TextAlign};
use folio_layout::{Item, ItemKind, Layout, Settings};
use rune::{Color, El, SpanStyle, TextHighlight, col, el, rich, text};

use crate::Book;
use crate::measure::{RuneMeasure, baseline_shifts, runs, strike_ranges};
use crate::select::covers;
use crate::state::State;
use crate::style::{CAPTION, color};
use crate::widgets::Paint;

/// What a chapter's items are drawn with.
#[derive(Clone)]
pub struct Canvas<'a> {
    pub s: &'a State,
    pub book: &'a Book,
    pub measure: RuneMeasure,
    pub paint: Paint,
    /// Coloured stretches of text: highlights, the selection, a search result.
    pub marks: Rc<[(Position, Position, Color)]>,
}

impl<'a> Canvas<'a> {
    /// For the chapter being read, with everything marked in it.
    pub fn new(
        s: &'a State,
        book: &'a Book,
        content: &Chapter,
        settings: &Settings,
        paint: Paint,
    ) -> Self {
        let chapter = book.at.chapter;
        let strength = if paint.palette.oled() { 0.45 } else { 0.38 };
        let mut marks: Vec<_> = book
            .highlights_in(chapter)
            .into_iter()
            .filter_map(|(i, start, end)| {
                let marker = book.about.highlights.get(i)?.marker;
                Some((start, end, color(marker.rgb()).alpha(strength)))
            })
            .collect();
        if let Some((_, end)) = s.found.filter(|(at, _)| at.chapter == chapter)
            && let Some((start, _)) = s.found
        {
            let end = Position {
                block: start.pos.block,
                byte: end,
            };
            marks.push((start.pos, end, paint.ink.alpha(0.2)));
        }
        if let Some(sel) = s.selection.filter(|sel| sel.chapter == chapter) {
            marks.push((sel.start, sel.end, color(SELECTED).alpha(0.38)));
        }
        Self {
            s,
            book,
            measure: book.measure(content, settings),
            paint,
            marks: marks.into(),
        }
    }

    pub fn item(&self, layout: &Layout, item: &Item) -> Option<El> {
        match &item.kind {
            ItemKind::Text { .. } => self.lines(layout, item),
            ItemKind::Image { path, alt } => Some(self.picture(item, path, alt)),
            ItemKind::Rule => Some(
                el().size(item.width, 1.0)
                    .offset(0.0, item.height / 2.0)
                    .fill(self.paint.ink.alpha(0.25)),
            ),
        }
    }

    fn lines(&self, layout: &Layout, item: &Item) -> Option<El> {
        let ink = self.paint.ink;
        let (run, fragment) = layout.fragment(item)?;
        let paragraph = &run.paragraph;
        let shifts = baseline_shifts(paragraph, &fragment.spans);
        let spans = runs(paragraph, &fragment.spans, Some(ink));
        // T6, T7: spaces take the reader's word spacing and what the line breaker chose. The
        // span's spacing replaces the paragraph's, so that goes in too.
        let spacing = fragment.spacing.iter().map(|(r, pts)| {
            SpanStyle::new(r.start, r.end).letter_spacing(*pts + paragraph.letter_spacing)
        });
        let strikes: Vec<_> = strike_ranges(&fragment.spans)
            .into_iter()
            .map(|(a, b)| (a, b, Some(ink)))
            .collect();
        let marks = self.marks.iter().flat_map(|&(start, end, colour)| {
            let range = covers(run, start, end);
            let drawn = range.map(|r| fragment.drawn(&r)).unwrap_or_default();
            drawn
                .into_iter()
                .map(move |r| TextHighlight::new(r, colour))
        });
        let marks: Vec<_> = marks.collect();
        // A little slack so device-scale rounding never re-wraps a measured line.
        let mut e = rich(fragment.text.clone(), spans)
            .span_styles(spacing)
            .text_highlights(marks)
            .font(self.measure.base_style(paragraph))
            .color(ink)
            .w(item.width + 2.0)
            .strikes(strikes);
        e = match paragraph.align {
            TextAlign::Center => e.align(rune::Align::Center),
            TextAlign::End => e.align(rune::Align::End),
            TextAlign::Start | TextAlign::Justify => e,
        };
        for (range, shift) in shifts {
            e = e.span_baseline_offset(range, shift);
        }
        Some(e)
    }

    fn picture(&self, item: &Item, path: &str, alt: &str) -> El {
        let label = if alt.is_empty() { "Image" } else { alt }.to_owned();
        let image = self
            .s
            .images
            .as_ref()
            .and_then(|c| self.book.image(path, &c.0))
            .filter(|img| img.error().is_none());
        let Some(img) = image else {
            return col()
                .size(item.width, item.height)
                .radius(6.0)
                .fill(self.paint.ink.alpha(0.06))
                .center()
                .role("image")
                .label(label.clone())
                .child(text(label).font(CAPTION).color(self.paint.muted));
        };
        el().size(item.width, item.height)
            .radius(2.0)
            .clip_rounded(2.0)
            .pixels(img.pixels())
            .opacity(if self.paint.palette.oled() { 0.8 } else { 1.0 })
            .role("image")
            .label(label)
    }
}

const SELECTED: folio_core::Rgb = folio_core::Rgb(0x4F, 0x9D, 0xDE);
