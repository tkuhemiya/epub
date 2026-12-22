//! The table of contents, from the EPUB 3 navigation document or the EPUB 2 NCX (DoD L1).

use roxmltree::{Document, Node, ParsingOptions};

use crate::package::LocalName;
use crate::path::resolve;

const OPS_NS: &str = "http://www.idpf.org/2007/ops";

/// One line of the table of contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TocEntry {
    pub title: String,
    /// The document it points into, as a container path.
    pub path: String,
    /// The element id in that document, if it doesn't point at its start.
    pub fragment: Option<String>,
    /// 0 for a top-level entry.
    pub depth: u8,
}

/// Reads whichever of the two forms `source`, found at `path`, is in. Nothing readable gives an
/// empty list: a book without contents still opens.
pub fn parse(source: &str, path: &str) -> Vec<TocEntry> {
    let options = ParsingOptions {
        allow_dtd: true,
        ..ParsingOptions::default()
    };
    // Navigation documents are XHTML, where this entity is common and XML doesn't know it.
    let source = source.replace("&nbsp;", "\u{a0}");
    let Ok(doc) = Document::parse_with_options(&source, options) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(map) = doc.descendants().find(|n| n.has_tag_name_local("navMap")) {
        ncx_points(map, path, 0, &mut out);
        return out;
    }
    let navs = || doc.descendants().filter(|n| n.has_tag_name_local("nav"));
    let is_toc = |n: &Node<'_, '_>| {
        n.attribute((OPS_NS, "type"))
            .is_some_and(|t| t.split_whitespace().any(|t| t == "toc"))
    };
    if let Some(list) = navs()
        .find(is_toc)
        .or_else(|| navs().next())
        .and_then(|nav| nav.descendants().find(|n| n.has_tag_name_local("ol")))
    {
        nav_items(list, path, 0, &mut out);
    }
    out
}

fn words(node: Node<'_, '_>) -> String {
    let text: String = node
        .descendants()
        .filter(Node::is_text)
        .filter_map(|n| n.text())
        .collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn entry(title: String, href: &str, base: &str, depth: u8) -> Option<TocEntry> {
    let (file, fragment) = match href.split_once('#') {
        Some((file, id)) => (file, Some(id.to_owned()).filter(|id| !id.is_empty())),
        None => (href, None),
    };
    let path = if file.is_empty() {
        base.to_owned()
    } else {
        resolve(base, file)
    };
    (!title.is_empty()).then_some(TocEntry {
        title,
        path,
        fragment,
        depth,
    })
}

fn ncx_points(parent: Node<'_, '_>, base: &str, depth: u8, out: &mut Vec<TocEntry>) {
    for point in parent
        .children()
        .filter(|n| n.has_tag_name_local("navPoint"))
    {
        let child = |name: &str| point.children().find(|n| n.has_tag_name_local(name));
        let title = child("navLabel").map(words).unwrap_or_default();
        if let Some(src) = child("content").and_then(|c| c.attribute("src")) {
            out.extend(entry(title, src, base, depth));
        }
        ncx_points(point, base, depth.saturating_add(1), out);
    }
}

fn nav_items(list: Node<'_, '_>, base: &str, depth: u8, out: &mut Vec<TocEntry>) {
    for item in list.children().filter(|n| n.has_tag_name_local("li")) {
        let label = item
            .children()
            .find(|n| n.has_tag_name_local("a") || n.has_tag_name_local("span"));
        let nested = item.children().find(|n| n.has_tag_name_local("ol"));
        if let Some(label) = label {
            // A heading with no link of its own ("Part One") leads to its first chapter.
            let href = label.attribute("href").or_else(|| {
                nested?
                    .descendants()
                    .find(|n| n.has_tag_name_local("a"))?
                    .attribute("href")
            });
            out.extend(href.and_then(|h| entry(words(label), h, base, depth)));
        }
        if let Some(nested) = nested {
            nav_items(nested, base, depth.saturating_add(1), out);
        }
    }
}
