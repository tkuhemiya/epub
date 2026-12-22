use crate::{
    BlockContent, BlockRole, FontFamily, ImageWidth, Side, Styling, TextAlign, parse_chapter,
};

fn parse(xhtml: &str, css: &str) -> crate::Chapter {
    let css = css.to_owned();
    parse_chapter(
        xhtml,
        "OEBPS/text/ch1.xhtml",
        Styling::Publisher,
        &mut |p| (p == "OEBPS/css/s.css").then(|| css.clone()),
    )
    .unwrap()
}

fn page(body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
<head><title>Chapter One</title><link rel="stylesheet" type="text/css" href="../css/s.css"/></head>
<body>{body}</body></html>"#
    )
}

#[test]
fn paragraphs_collapse_whitespace_and_keep_inline_styles() {
    let ch = parse(&page("<p>  Hello,\n   <i>dear</i>  <b>world</b>. </p>"), "");
    assert_eq!(ch.title.as_deref(), Some("Chapter One"));
    assert_eq!(ch.blocks.len(), 1);
    let BlockContent::Text { text, spans } = &ch.blocks[0].content else {
        panic!()
    };
    assert_eq!(text, "Hello, dear world.");
    let italic: Vec<&str> = spans
        .iter()
        .filter(|s| s.style.italic)
        .map(|s| &text[s.range.clone()])
        .collect();
    assert_eq!(italic, ["dear"]);
    let bold: Vec<&str> = spans
        .iter()
        .filter(|s| s.style.weight >= 700)
        .map(|s| &text[s.range.clone()])
        .collect();
    assert_eq!(bold, ["world"]);
    assert_eq!(spans.first().unwrap().range.start, 0);
    assert_eq!(spans.last().unwrap().range.end, text.len());
}

#[test]
fn publisher_css_applies_with_specificity_and_important() {
    let css = "p { text-indent: 1em } p.first { text-indent: 0 } .c { text-align: center; font-size: 150% } h2 { margin-top: 3em }";
    let ch = parse(
        &page(r#"<h2>Title</h2><p class="first">One</p><p>Two</p><p class="c">Three</p>"#),
        css,
    );
    assert_eq!(ch.blocks.len(), 4);
    assert_eq!(ch.blocks[0].style.role, BlockRole::Heading(2));
    assert!(
        (ch.blocks[0].style.margin_top_em - 3.0 * 1.4).abs() < 0.01,
        "em margins are in the heading's own size"
    );
    assert_eq!(ch.blocks[1].style.indent_em, 0.0);
    assert_eq!(ch.blocks[2].style.indent_em, 1.0);
    assert_eq!(ch.blocks[3].style.align, TextAlign::Center);
    assert_eq!(ch.blocks[3].style.role, BlockRole::Styled);
    assert!((ch.blocks[3].style.text.size_em - 1.5).abs() < 0.01);
}

#[test]
fn plain_styling_ignores_the_book_css() {
    let xhtml = page(r#"<p class="c">Three</p>"#);
    let css = ".c { text-align: center }".to_owned();
    let ch = parse_chapter(&xhtml, "OEBPS/text/ch1.xhtml", Styling::Plain, &mut |_| {
        Some(css.clone())
    })
    .unwrap();
    assert_eq!(ch.blocks[0].style.align, TextAlign::Start);
}

#[test]
fn line_breaks_hidden_elements_and_images() {
    let ch = parse(
        &page(
            r#"<p>Roses are red,<br/>violets are blue</p><p style="display:none">gone</p><span class="pagenum" style="position:absolute">[Pg 1]</span><img src="../images/a.png" alt="A map"/><hr/>"#,
        ),
        "",
    );
    assert_eq!(
        ch.blocks[0].text(),
        Some("Roses are red,\nviolets are blue")
    );
    assert_eq!(ch.blocks.len(), 3);
    assert_eq!(
        ch.blocks[1].content,
        BlockContent::Image {
            path: "OEBPS/images/a.png".into(),
            alt: "A map".into(),
            width: ImageWidth::Natural,
            float: None,
        }
    );
    assert_eq!(ch.blocks[2].content, BlockContent::Rule);
}

#[test]
fn links_noterefs_anchors_and_footnotes() {
    let ch = parse(
        &page(
            r##"<p id="p1">See<a href="#n1" epub:type="noteref">1</a> and <a href="ch2.xhtml#x">there</a>.</p>
        <aside id="n1" epub:type="footnote"><p>The note.</p></aside><p id="p2">After.</p>"##,
        ),
        "",
    );
    assert_eq!(ch.blocks.len(), 2, "footnote kept out of the flow");
    let BlockContent::Text { spans, .. } = &ch.blocks[0].content else {
        panic!()
    };
    let note = spans.iter().find(|s| s.noteref).unwrap();
    assert_eq!(note.link.as_deref(), Some("OEBPS/text/ch1.xhtml#n1"));
    let other = spans
        .iter()
        .find(|s| s.link.as_deref() == Some("OEBPS/text/ch2.xhtml#x"))
        .unwrap();
    assert!(!other.noteref);
    assert_eq!(ch.notes["n1"][0].text(), Some("The note."));
    assert_eq!(ch.anchors["p2"].block, 1);
}

#[test]
fn nested_blocks_and_lists() {
    let ch = parse(
        &page(
            r"<blockquote><p>Quoted</p></blockquote><ol><li>One</li><li>Two</li></ol><div>Loose <p>Inner</p> tail</div>",
        ),
        "",
    );
    let texts: Vec<_> = ch.blocks.iter().filter_map(|b| b.text()).collect();
    assert_eq!(
        texts,
        ["Quoted", "1. One", "2. Two", "Loose", "Inner", "tail"]
    );
    assert!(ch.blocks[0].style.margin_left_em >= 1.5);
}

#[test]
fn html_entities_are_repaired() {
    let ch = parse(&page("<p>a&nbsp;b &mdash; c&amp;d</p>"), "");
    assert_eq!(ch.blocks[0].text(), Some("a\u{a0}b — c&d"));
}

#[test]
fn preformatted_text_keeps_its_lines_but_not_the_leading_newline() {
    let ch = parse(&page("<pre>\n  one\n    two</pre>"), "");
    assert_eq!(ch.blocks[0].text(), Some("  one\n    two"));
    assert_eq!(ch.blocks[0].style.role, BlockRole::Pre);
}

// DoD L1, L2: a table is a grid; each row is one block and no cell's text is lost.
#[test]
fn tables_become_rows_of_cells() {
    let ch = parse(
        &page(
            r#"<p>Before</p><table><caption>Prices</caption><thead><tr><th>Item</th><th>Cost</th></tr></thead>
        <tbody><tr><td rowspan="2"><p>Tea</p><p>(green)</p></td><td style="text-align:right">4d</td></tr>
        <tr><td>5d <img src="a.png" alt=""/></td></tr></tbody></table><p>After</p>"#,
        ),
        "",
    );
    let texts: Vec<_> = ch.blocks.iter().filter_map(|b| b.text()).collect();
    assert_eq!(
        texts,
        [
            "Before",
            "Prices",
            "Item\tCost",
            "Tea\n(green)\t4d",
            "5d",
            "After"
        ]
    );
    let row = ch.blocks[3].row.as_ref().unwrap();
    assert_eq!(row.cells.len(), 2);
    assert_eq!(row.cells[1].align, TextAlign::End);
    assert_eq!(row.columns.len(), 2);
    let last = ch.blocks[4].row.as_ref().unwrap();
    assert_eq!(last.cells[0].column, 1, "the tall cell holds column one");
    assert!(matches!(ch.blocks[5].content, BlockContent::Image { .. }));
}

// DoD L1: a table with one column only places content; it flows.
#[test]
fn layout_tables_flow_as_ordinary_text() {
    let ch = parse(
        &page("<table><tr><td><p>One</p><p>Two</p></td></tr></table>"),
        "",
    );
    let texts: Vec<_> = ch.blocks.iter().filter_map(|b| b.text()).collect();
    assert_eq!(texts, ["One", "Two"]);
    assert!(ch.blocks.iter().all(|b| b.row.is_none()));
}

// DoD L2: images float; words never do.
#[test]
fn only_images_float() {
    let css = ".l { float: left; width: 40% } .r { float: right; width: 5em }";
    let ch = parse(
        &page(
            r#"<div class="l"><img src="a.png" alt=""/></div><img class="r" src="b.png" alt=""/><p><span class="l">O</span>nce</p>"#,
        ),
        css,
    );
    let image = |i: usize| match &ch.blocks[i].content {
        BlockContent::Image { width, float, .. } => (*width, *float),
        _ => panic!("no image at {i}"),
    };
    assert_eq!(image(0), (ImageWidth::Share(0.4), Some(Side::Left)));
    assert_eq!(image(1), (ImageWidth::Em(5.0), Some(Side::Right)));
    assert_eq!(ch.blocks[2].text(), Some("Once"));
}

// DoD L2: padding, breaks after, keeping together, line height.
#[test]
fn box_and_page_break_properties_apply() {
    let css = ".a { padding: 1em 2em; page-break-after: always } .b { break-inside: avoid; line-height: 160% }";
    let ch = parse(&page(r#"<p class="a">One</p><p class="b">Two</p>"#), css);
    let (a, b) = (&ch.blocks[0].style, &ch.blocks[1].style);
    assert!((a.margin_top_em - 1.0).abs() < 1e-4 && (a.margin_left_em - 2.0).abs() < 1e-4);
    assert!(b.break_before && b.keep_together);
    assert_eq!(b.line_height, Some(1.6));
}

// DoD L1: the book's fonts are named, with files found from the stylesheet's own folder.
#[test]
fn embedded_fonts_are_listed() {
    let css = r#"@font-face { font-family: "Old Face"; src: url("../fonts/old.otf") format("opentype") }
        h1 { font-family: "old face", serif }"#;
    let ch = parse(&page("<h1>Title</h1>"), css);
    assert_eq!(ch.families, ["Old Face"]);
    assert_eq!(ch.fonts[0].path, "OEBPS/fonts/old.otf");
    assert_eq!(ch.blocks[0].style.text.family, FontFamily::Embedded(0));
}

// DoD L1: drawings in the text are kept as images; an <svg> cover wrapper is just its image.
#[test]
fn drawings_and_linked_images_are_kept() {
    let ch = parse(
        &page(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 5"><title>A line</title><path d="M0 0L10 5"/></svg>
        <svg xmlns="http://www.w3.org/2000/svg"><image href="c.jpg"/></svg><a href="big.png"><img src="small.png" alt="Map"/></a>"#,
        ),
        "",
    );
    let paths: Vec<_> = ch
        .blocks
        .iter()
        .map(|b| match &b.content {
            BlockContent::Image { path, .. } => path.as_str(),
            _ => panic!(),
        })
        .collect();
    assert!(ch.drawings[paths[0]].contains("M0 0L10 5"));
    assert_eq!(paths[1..], ["OEBPS/text/c.jpg", "OEBPS/text/small.png"]);
}

// DoD L1, N7: a note nothing in the chapter points at stays on the page, so it can be read.
#[test]
fn unlinked_notes_stay_in_the_text() {
    let ch = parse(
        &page(r#"<p>Text</p><aside id="n9" epub:type="footnote"><p>Orphan.</p></aside>"#),
        "",
    );
    assert_eq!(ch.blocks[1].text(), Some("Orphan."));
    assert!(ch.notes.is_empty());
}

// DoD L3: plain mode ignores style attributes as well as stylesheets.
#[test]
fn plain_mode_ignores_style_attributes() {
    let xhtml = page(r#"<p style="font-size: 4em; display: none">Still here</p>"#);
    let ch = parse_chapter(&xhtml, "c.xhtml", Styling::Plain, &mut |_| None).unwrap();
    assert_eq!(ch.blocks[0].text(), Some("Still here"));
    assert!((ch.blocks[0].style.text.size_em - 1.0).abs() < 1e-4);
}

// DoD L2, T1: books often shrink the root so they can count in tens. Sizes are what they come to
// against the book's own body text, which is the reader's size.
#[test]
fn sizes_are_measured_against_the_book_body() {
    let css = "html { font-size: 62.5% } body { font-size: 1.6rem } li { font-size: 1.6rem }
        h2 { font-size: 3.2rem; margin-top: 1.6rem } .px { font-size: 8px }";
    let ch = parse(
        &page(r#"<h2>Two</h2><ul><li>One</li></ul><p class="px">Half</p>"#),
        css,
    );
    let sizes: Vec<f32> = ch.blocks.iter().map(|b| b.style.text.size_em).collect();
    for (got, want) in sizes.iter().zip([2.0, 1.0, 0.5]) {
        assert!((got - want).abs() < 0.001, "{sizes:?}");
    }
    assert!((ch.blocks[0].style.margin_top_em - 1.0).abs() < 0.001);
}
