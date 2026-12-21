use std::io::{Cursor, Write};

use crate::{Epub, EpubError, TocEntry};

const CONTAINER: &str = r#"<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>"#;

const OPF: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:identifier id="id">urn:uuid:1234</dc:identifier>
    <dc:title>  The   Test Book </dc:title>
    <dc:creator>Ada Writer</dc:creator>
    <dc:creator>Ben Editor</dc:creator>
    <dc:language>en</dc:language>
  </metadata>
  <manifest>
    <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
    <item id="c1" href="text/ch1.xhtml" media-type="application/xhtml+xml"/>
    <item id="c2" href="text/ch2.xhtml" media-type="application/xhtml+xml"/>
    <item id="css" href="style.css" media-type="text/css"/>
  </manifest>
  <spine><itemref idref="c1"/><itemref idref="missing"/><itemref idref="c2"/></spine>
</package>"#;

fn build(files: &[(&str, &str)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    for (name, body) in files {
        zip.start_file(*name, opts).unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn sample() -> Vec<u8> {
    build(&[
        ("mimetype", "application/epub+zip"),
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/content.opf", OPF),
        ("OEBPS/nav.xhtml", "<html/>"),
        ("OEBPS/text/ch1.xhtml", "<p>One</p>"),
        ("OEBPS/text/ch2.xhtml", "<p>Two</p>"),
    ])
}

#[test]
fn reads_metadata_spine_and_chapters_in_order() {
    let mut book = Epub::open(Cursor::new(sample())).unwrap();
    let meta = &book.package().metadata;
    assert_eq!(meta.title.as_deref(), Some("The Test Book"));
    assert_eq!(meta.creators, ["Ada Writer", "Ben Editor"]);
    assert_eq!(meta.language.as_deref(), Some("en"));
    assert_eq!(book.package().spine_len(), 2, "unknown idrefs are skipped");
    assert_eq!(book.spine_item(0).unwrap(), b"<p>One</p>");
    assert_eq!(book.spine_item(1).unwrap(), b"<p>Two</p>");
    let nav = book
        .package()
        .nav
        .and_then(|i| book.package().manifest.get(i));
    assert_eq!(nav.map(|n| n.path.as_str()), Some("OEBPS/nav.xhtml"));
}

#[test]
fn a_spine_index_past_the_end_is_an_error() {
    let mut book = Epub::open(Cursor::new(sample())).unwrap();
    assert!(matches!(
        book.spine_item(9),
        Err(EpubError::SpineOutOfRange(9))
    ));
}

#[test]
fn a_zip_without_container_xml_says_what_is_missing() {
    let bytes = build(&[("mimetype", "application/epub+zip")]);
    let err = Epub::open(Cursor::new(bytes)).err().unwrap();
    assert!(err.to_string().contains("META-INF/container.xml"), "{err}");
}

#[test]
fn a_file_that_is_not_a_zip_is_rejected() {
    assert!(matches!(
        Epub::open(Cursor::new(b"not a zip".to_vec())),
        Err(EpubError::Zip(_))
    ));
}

#[test]
fn spine_sizes_and_resource_prefix_avoid_full_reads() {
    let mut book = Epub::open(Cursor::new(sample())).unwrap();
    assert_eq!(book.spine_sizes(), [10, 10]);
    assert_eq!(
        book.resource_prefix("OEBPS/text/ch1.xhtml", 5).unwrap(),
        b"<p>On"
    );
}

fn contents(entries: &[TocEntry]) -> Vec<(&str, &str, Option<&str>, u8)> {
    entries
        .iter()
        .map(|e| {
            (
                e.title.as_str(),
                e.path.as_str(),
                e.fragment.as_deref(),
                e.depth,
            )
        })
        .collect()
}

// DoD L1: the EPUB 3 contents, nested, and a part heading without a link of its own.
#[test]
fn contents_come_from_the_navigation_document() {
    let nav = r#"<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body>
      <nav epub:type="landmarks"><ol><li><a href="x.xhtml">No</a></li></ol></nav>
      <nav epub:type="toc"><ol>
        <li><span>Part&nbsp;One</span><ol><li><a href="text/ch1.xhtml#s1">The <i>first</i></a></li></ol></li>
        <li><a href="text/ch2.xhtml">Second</a></li></ol></nav></body></html>"#;
    let mut book = Epub::open(Cursor::new(build(&[
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/content.opf", OPF),
        ("OEBPS/nav.xhtml", nav),
    ])))
    .unwrap();
    assert_eq!(
        contents(&book.toc()),
        [
            ("Part One", "OEBPS/text/ch1.xhtml", Some("s1"), 0),
            ("The first", "OEBPS/text/ch1.xhtml", Some("s1"), 1),
            ("Second", "OEBPS/text/ch2.xhtml", None, 0),
        ]
    );
}

// DoD L1, L8, P5: an EPUB 2 book's contents, cover and subjects.
#[test]
fn an_epub_2_book_has_contents_a_cover_and_subjects() {
    let opf = r#"<package xmlns="http://www.idpf.org/2007/opf" version="2.0">
      <metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Old</dc:title>
        <dc:subject>Gothic fiction</dc:subject><meta name="cover" content="pic"/></metadata>
      <manifest><item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
        <item id="pic" href="front.jpg" media-type="image/jpeg"/>
        <item id="c1" href="ch1.html" media-type="application/xhtml+xml"/></manifest>
      <spine toc="ncx"><itemref idref="c1"/></spine></package>"#;
    let ncx = r#"<!DOCTYPE ncx PUBLIC "-//NISO//DTD ncx 2005-1//EN" "http://www.daisy.org/z3986/2005/ncx-2005-1.dtd">
      <ncx xmlns="http://www.daisy.org/z3986/2005/ncx/"><navMap>
        <navPoint><navLabel><text>One</text></navLabel><content src="ch1.html"/>
          <navPoint><navLabel><text>One A</text></navLabel><content src="ch1.html#a"/></navPoint>
        </navPoint></navMap></ncx>"#;
    let mut book = Epub::open(Cursor::new(build(&[
        ("META-INF/container.xml", CONTAINER),
        ("OEBPS/content.opf", opf),
        ("OEBPS/toc.ncx", ncx),
    ])))
    .unwrap();
    assert_eq!(
        contents(&book.toc()),
        [
            ("One", "OEBPS/ch1.html", None, 0),
            ("One A", "OEBPS/ch1.html", Some("a"), 1),
        ]
    );
    let package = book.package();
    let cover = package.cover.and_then(|i| package.manifest.get(i));
    assert_eq!(cover.map(|c| c.path.as_str()), Some("OEBPS/front.jpg"));
    assert!(package.metadata.is_fiction());
}
