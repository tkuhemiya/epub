use crate::{BlockContent, BlockRole, Styling, TextAlign, parse_chapter};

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
            alt: "A map".into()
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
