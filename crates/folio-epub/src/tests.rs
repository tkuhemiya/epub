use std::io::{Cursor, Write};

use crate::{Epub, EpubError};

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
