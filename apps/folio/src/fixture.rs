//! A made-up EPUB for scenes and tests, zipped from `fixtures/css` when asked for. It goes in
//! through the same door as any book.

use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use folio_core::Look;
use folio_ui::{Spot, State};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::open_bytes;

/// Pages in reading order.
pub const PAGES: [&str; 12] = [
    "text",
    "box",
    "css-text",
    "fonts",
    "display",
    "floats",
    "breaks",
    "selectors",
    "tables",
    "svg",
    "kitchen-sink",
    "broken",
];
const OTHERS: [(&str, &str); 3] = [
    ("book.css", "text/css"),
    ("square.svg", "image/svg+xml"),
    ("fixture-font.ttf", "font/ttf"),
];

const CONTAINER: &str = r#"<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container" version="1.0"><rootfiles><rootfile full-path="book/package.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#;

/// The fixtures, from the repo's root or from this crate (where its tests run).
fn folder() -> PathBuf {
    let here = Path::new("apps/folio/fixtures/css");
    if here.is_dir() {
        here.to_owned()
    } else {
        PathBuf::from("fixtures/css")
    }
}

fn package() -> String {
    let items: String = PAGES
        .iter()
        .map(|p| (format!("{p}.xhtml"), "application/xhtml+xml"))
        .chain(OTHERS.iter().map(|(f, kind)| ((*f).to_owned(), *kind)))
        .flat_map(|(file, kind)| {
            [
                format!(r#"<item id="{file}" href="{file}""#),
                format!(r#" media-type="{kind}""#),
                if file == "square.svg" {
                    r#" properties="cover-image"/>"#.to_owned()
                } else {
                    "/>".to_owned()
                },
            ]
        })
        .collect();
    let spine: Vec<String> = PAGES
        .iter()
        .map(|p| format!(r#"<itemref idref="{p}.xhtml"/>"#))
        .collect();
    format!(
        r#"<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">folio-fixture</dc:identifier><dc:title>The Fixture Book</dc:title><dc:creator>Edward Bulwer-Lytton</dc:creator><dc:language>en-GB</dc:language><dc:subject>Fiction</dc:subject></metadata><manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>{items}</manifest><spine>{}</spine></package>"#,
        spine.concat()
    )
}

fn nav() -> String {
    let entry = |p: &str| {
        let title = p.replace('-', " ");
        format!(r#"<li><a href="{p}.xhtml">{title}</a></li>"#)
    };
    let pages: Vec<String> = PAGES.iter().map(|p| entry(p)).collect();
    format!(
        r#"<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body><nav epub:type="toc"><ol>{}</ol></nav></body></html>"#,
        pages.concat()
    )
}

/// The whole book, or None away from the repo.
pub fn epub() -> Option<Vec<u8>> {
    let folder = folder();
    let mut files = vec![
        ("META-INF/container.xml".to_owned(), CONTAINER.into()),
        ("book/package.opf".to_owned(), package().into_bytes()),
        ("book/nav.xhtml".to_owned(), nav().into_bytes()),
    ];
    let pages = PAGES.iter().map(|p| format!("{p}.xhtml"));
    let others = OTHERS.iter().map(|(f, _)| (*f).to_owned());
    for file in pages.chain(others) {
        let bytes = std::fs::read(folder.join(&file)).ok()?;
        files.push((format!("book/{file}"), bytes));
    }
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in files {
        zip.start_file(name, SimpleFileOptions::default()).ok()?;
        zip.write_all(&bytes).ok()?;
    }
    Some(zip.finish().ok()?.into_inner())
}

/// Opens the fixture book at a page, in a look of its own.
pub fn show(s: &mut State, page: &str, look: Look) {
    s.prefs.look = look;
    let opened = epub().map(|bytes| open_bytes(s, None, bytes));
    if opened.is_some_and(|r| r.is_ok())
        && let Some(book) = &mut s.book
    {
        book.at = Spot {
            chapter: PAGES.iter().position(|p| *p == page).unwrap_or(0),
            ..Spot::default()
        };
    }
}

#[cfg(test)]
mod tests {
    use folio_core::{Formatting, Look};
    use folio_layout::ItemKind;
    use folio_ui::State;

    use super::{PAGES, show};

    /// Everything drawn of a page of the fixture book, picture descriptions included.
    fn drawn(page: &str, formatting: Formatting) -> String {
        let mut s = State::default();
        let look = Look {
            formatting,
            ..Look::default()
        };
        show(&mut s, page, look);
        let settings = s.page_settings(412.0, 892.0, 0.0, 0.0, false);
        let book = s.book.as_ref().unwrap();
        let layout = book.layout(book.at.chapter, &settings).unwrap();
        let items = layout.pages.iter().flat_map(|p| &p.items);
        items
            .map(|i| match &i.kind {
                ItemKind::Image { alt, .. } => alt.clone(),
                _ => layout.fragment(i).map(|f| f.1.text).unwrap_or_default(),
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    // DoD L2: every page of the CSS list opens, whatever is in it, and what it hides stays hidden.
    #[test]
    fn every_css_page_draws_its_text_and_nothing_hidden() {
        for page in PAGES {
            for formatting in [Formatting::Publisher, Formatting::Mine] {
                let text = drawn(page, formatting);
                assert!(text.len() > 60, "{page} is nearly empty: {text}");
                assert!(!text.contains("SECRET"), "{page} shows what it hides");
            }
        }
    }

    // DoD L3: what a broken stylesheet hides or mangles is back in plain mode.
    #[test]
    fn the_broken_page_is_whole_in_plain_mode() {
        let (theirs, plain) = (
            drawn("broken", Formatting::Publisher),
            drawn("broken", Formatting::Plain),
        );
        for kept in ["emphasis", "With both of its items", "A square"] {
            assert!(plain.contains(kept), "{kept} is missing: {plain}");
        }
        assert!(!theirs.contains("With both"));
    }
}
