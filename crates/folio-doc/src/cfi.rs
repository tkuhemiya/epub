//! EPUB canonical fragment identifiers: places in a book that don't depend on how it is laid out
//! (DoD H2). Folio writes the plain form, `epubcfi(/6/8!/4/10/3:12)`.

use crate::model::{Block, Chapter, Position, Source};

/// The CFI of `pos` in spine item `spine`. `chapter` is that item, parsed in any styling.
#[must_use]
pub fn book_cfi(spine: usize, chapter: &Chapter, pos: Position) -> Option<String> {
    let block = chapter.blocks.get(pos.block)?;
    let source = block
        .sources
        .iter()
        .rfind(|s| s.start <= pos.byte)
        .or_else(|| block.sources.first())?;
    let step = 2 * (spine + 1);
    let path = &source.path;
    if source.marks.is_empty() {
        return Some(format!("epubcfi(/6/{step}!{path})"));
    }
    let offset = source_offset(block, source, pos.byte);
    Some(format!("epubcfi(/6/{step}!{path}:{offset})"))
}

/// The spine index a CFI points into.
#[must_use]
pub fn chapter_of_cfi(cfi: &str) -> Option<usize> {
    let (package, _) = parts(cfi)?;
    let step: usize = package
        .rsplit('/')
        .next()?
        .split('[')
        .next()?
        .parse()
        .ok()?;
    (step >= 2 && step.is_multiple_of(2)).then(|| step / 2 - 1)
}

fn parts(cfi: &str) -> Option<(&str, &str)> {
    cfi.trim()
        .strip_prefix("epubcfi(")?
        .strip_suffix(')')?
        .split_once('!')
}

/// UTF-16 offset in the source node of byte `at` in the block's text.
fn source_offset(block: &Block, source: &Source, at: usize) -> usize {
    let rel = at.saturating_sub(source.start).min(source.len);
    let (from, offset) = source
        .marks
        .iter()
        .rfind(|(byte, _)| *byte <= rel)
        .copied()
        .unwrap_or_default();
    let between = block
        .text()
        .and_then(|t| t.get(source.start + from..source.start + rel))
        .unwrap_or_default();
    offset + between.encode_utf16().count()
}

/// The byte in the block's text that came from UTF-16 `offset` in the source node.
fn text_byte(block: &Block, source: &Source, offset: usize) -> usize {
    let (from, start) = source
        .marks
        .iter()
        .rfind(|(_, o)| *o <= offset)
        .copied()
        .unwrap_or_default();
    let end = source
        .marks
        .iter()
        .map(|(byte, _)| *byte)
        .find(|b| *b > from)
        .unwrap_or(source.len);
    let run = block
        .text()
        .and_then(|t| t.get(source.start + from..source.start + end))
        .unwrap_or_default();
    let mut left = offset.saturating_sub(start);
    let mut byte = 0;
    for ch in run.chars() {
        if left < ch.len_utf16() {
            break;
        }
        left -= ch.len_utf16();
        byte += ch.len_utf8();
    }
    source.start + from + byte
}

impl Chapter {
    /// Where a CFI points in this chapter, if its text node is here.
    #[must_use]
    pub fn position_of_cfi(&self, cfi: &str) -> Option<Position> {
        let (_, inner) = parts(cfi)?;
        let (path, offset) = match inner.split_once(':') {
            Some((p, o)) => (p, o.split('[').next()?.parse::<usize>().ok()?),
            None => (inner, 0),
        };
        // `[id]` assertions are hints; the numbers are enough here.
        let path: String = path
            .split('/')
            .skip(1)
            .flat_map(|step| ["/", step.split('[').next().unwrap_or_default()])
            .collect();
        let mut best = None;
        for (index, block) in self.blocks.iter().enumerate() {
            for source in block.sources.iter().filter(|s| s.path == path) {
                // One text node can span blocks (a <br> run, a pre); take the last that starts
                // at or before the offset.
                let first = source.marks.first().map_or(0, |(_, o)| *o);
                if best.is_none() || first <= offset {
                    best = Some(Position {
                        block: index,
                        byte: text_byte(block, source, offset),
                    });
                }
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::{book_cfi, chapter_of_cfi};
    use crate::{Position, Styling, parse_chapter};

    const XHTML: &str = r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>T</title></head>
<body><h1>One</h1>
<p>It was a   dark
   and <em>stormy</em> night<!-- c -->; the rain fell.</p>
<table><tr><td>left</td><td>right 🌧 cell</td></tr></table></body></html>"#;

    // DoD H2: every place in the text survives a trip through its CFI, in either styling.
    #[test]
    fn cfis_round_trip_through_collapsed_text() {
        let own = parse_chapter(XHTML, "c.xhtml", Styling::Publisher, &mut |_| None).unwrap();
        let plain = parse_chapter(XHTML, "c.xhtml", Styling::Plain, &mut |_| None).unwrap();
        let mut seen = 0;
        for (block, b) in own.blocks.iter().enumerate() {
            let text = b.text().unwrap();
            for (byte, ch) in text.char_indices().filter(|(_, c)| c.is_alphabetic()) {
                let pos = Position { block, byte };
                let cfi = book_cfi(3, &own, pos).unwrap();
                assert_eq!(chapter_of_cfi(&cfi), Some(3));
                let back = plain.position_of_cfi(&cfi).unwrap();
                assert_eq!(back, pos, "{ch} at {pos:?} went through {cfi}");
                seen += 1;
            }
        }
        assert!(seen > 40);
    }

    #[test]
    fn it_reads_the_standard_form() {
        let ch = parse_chapter(XHTML, "c.xhtml", Styling::Publisher, &mut |_| None).unwrap();
        // The second element child of body, its first text node, character 7: "a".
        let pos = ch.position_of_cfi("epubcfi(/6/8!/4/4[p1]/1:7)").unwrap();
        assert_eq!(
            &ch.blocks[pos.block].text().unwrap()[pos.byte..pos.byte + 6],
            "a dark"
        );
        assert!(ch.position_of_cfi("epubcfi(/6/8!/4/98/1:0)").is_none());
        assert!(chapter_of_cfi("nonsense").is_none());
    }
}
