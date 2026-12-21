use crate::{Library, SavedSpot, image_size, sha256_hex};

#[test]
fn sha256_matches_the_standard_vectors() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let long = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
    assert_eq!(
        sha256_hex(long),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
    let million = vec![b'a'; 1_000_000];
    assert_eq!(
        sha256_hex(&million),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
}

fn temp_library(name: &str) -> Library {
    let root =
        std::env::temp_dir().join(format!("folio-library-test-{name}-{}", std::process::id()));
    if root.exists() {
        std::fs::remove_dir_all(&root).unwrap();
    }
    Library::new(root)
}

#[test]
fn the_same_bytes_are_the_same_book() {
    // DoD L7b: tapping the same file again reuses the library copy.
    let lib = temp_library("dedupe");
    let a = lib.add(b"pretend epub").unwrap();
    let b = lib.add(b"pretend epub").unwrap();
    let c = lib.add(b"another epub").unwrap();
    assert_eq!(a, b);
    assert_ne!(a, c);
    assert_eq!(lib.ids().len(), 2);
    assert_eq!(std::fs::read(lib.book_path(&a)).unwrap(), b"pretend epub");
    std::fs::remove_dir_all(lib.root()).unwrap();
}

#[test]
fn positions_survive_a_reopen() {
    // DoD N4
    let lib = temp_library("spot");
    assert_eq!(lib.spot("x"), None);
    let spot = SavedSpot {
        chapter: 3,
        block: 41,
        byte: 120,
    };
    lib.save_spot("x", spot).unwrap();
    lib.save_spot("x", SavedSpot { byte: 121, ..spot }).unwrap();
    let reopened = Library::new(lib.root());
    assert_eq!(reopened.spot("x"), Some(SavedSpot { byte: 121, ..spot }));
    std::fs::remove_dir_all(lib.root()).unwrap();
}

#[test]
fn image_sizes_come_from_headers() {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend_from_slice(&640u32.to_be_bytes());
    png.extend_from_slice(&480u32.to_be_bytes());
    assert_eq!(image_size(&png), Some((640, 480)));
    let gif = b"GIF89a\x20\x00\x10\x00";
    assert_eq!(image_size(gif), Some((32, 16)));
    let jpeg = [
        0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x01, 0x2C, 0x00, 0xC8, 0x03, 0, 0, 0,
    ];
    assert_eq!(image_size(&jpeg), Some((200, 300)));
    assert_eq!(image_size(b"nope"), None);
}

// DoD R1: every page read is kept, in order, and a torn last line from a crash is skipped.
#[test]
fn the_reading_log_keeps_pages_in_order_and_skips_a_torn_line() {
    use crate::LoggedPage;
    use std::io::Write as _;
    let lib = temp_library("log");
    let page = |at: i64, title: &str| LoggedPage {
        at,
        offset: 19_800,
        dwell_secs: 42,
        words: 260,
        book: "abc123".into(),
        title: title.into(),
    };
    lib.log_page(&page(
        1_700_000_000,
        "Frankenstein; or, The Modern Prometheus",
    ))
    .unwrap();
    lib.log_page(&page(1_700_000_042, "Two\nLines")).unwrap();
    std::fs::OpenOptions::new()
        .append(true)
        .open(lib.root().join("reading-log"))
        .unwrap()
        .write_all(b"1700000099 19800 42 260 abc")
        .unwrap();
    let log = lib.reading_log();
    assert_eq!(
        log,
        [
            page(1_700_000_000, "Frankenstein; or, The Modern Prometheus"),
            page(1_700_000_042, "Two Lines")
        ]
    );
    std::fs::remove_dir_all(lib.root()).unwrap();
}

#[test]
fn theme_and_face_prefs_survive_a_reopen() {
    let lib = temp_library("prefs");
    assert_eq!(lib.prefs(), None);
    lib.save_prefs("night", "garamond").unwrap();
    lib.save_prefs("dark", "inter").unwrap();
    let reopened = Library::new(lib.root());
    assert_eq!(reopened.prefs(), Some(("dark".into(), "inter".into())));
    std::fs::remove_dir_all(lib.root()).unwrap();
}

// The app reopens the last book on start; a book no longer in the library isn't offered.
#[test]
fn the_last_opened_book_is_remembered_while_it_exists() {
    let lib = temp_library("last");
    assert_eq!(lib.last(), None);
    let a = lib.add(b"first book").unwrap();
    let b = lib.add(b"second book").unwrap();
    lib.set_last(&a).unwrap();
    lib.set_last(&b).unwrap();
    assert_eq!(lib.last(), Some(b.clone()));
    std::fs::remove_file(lib.book_path(&b)).unwrap();
    assert_eq!(lib.last(), None);
    std::fs::remove_dir_all(lib.root()).unwrap();
}

// DoD L8: cached book metadata lists most recently opened books and tracks percent.
#[test]
fn meta_round_trips_and_entries_sort_by_recent() {
    let lib = temp_library("meta");
    let a = lib.add(b"book-a").unwrap();
    let b = lib.add(b"book-b").unwrap();
    lib.save_meta(&crate::BookMeta {
        id: a.clone(),
        title: "Alpha\nLine".into(),
        author: "Author One".into(),
        opened_at: 100,
        percent: 15,
    })
    .unwrap();
    lib.save_meta(&crate::BookMeta {
        id: b.clone(),
        title: "Beta".into(),
        author: "Author Two".into(),
        opened_at: 200,
        percent: 0,
    })
    .unwrap();
    lib.save_percent(&a, 42).unwrap();
    let entries = lib.entries();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].id, b);
    assert_eq!(entries[1].id, a);
    assert_eq!(entries[1].title, "Alpha Line");
    assert_eq!(entries[1].percent, 42);
    std::fs::remove_dir_all(lib.root()).unwrap();
}
