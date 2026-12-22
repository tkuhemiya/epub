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
        ..LoggedPage::default()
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
fn settings_survive_a_reopen() {
    let lib = temp_library("prefs");
    assert_eq!(lib.prefs(), None);
    lib.save_prefs("theme=night\n").unwrap();
    lib.save_prefs("theme=dark\n").unwrap();
    let reopened = Library::new(lib.root());
    assert_eq!(reopened.prefs().as_deref(), Some("theme=dark\n"));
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
        standing: crate::Standing::default(),
    })
    .unwrap();
    lib.save_meta(&crate::BookMeta {
        id: b.clone(),
        title: "Beta".into(),
        author: "Author Two".into(),
        opened_at: 200,
        percent: 0,
        standing: crate::Standing::default(),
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

// DoD L8: a status and collections of the reader's own outlast reopening the book.
#[test]
fn standing_is_kept_when_the_book_is_opened_again() {
    let lib = temp_library("standing");
    let meta = crate::BookMeta {
        id: "a".into(),
        title: "Alpha".into(),
        author: String::new(),
        opened_at: 1,
        percent: 0,
        standing: crate::Standing::default(),
    };
    lib.save_meta(&meta).unwrap();
    lib.set_standing("a", |s| {
        s.status = Some("finished".into());
        s.collections = vec!["Sea stories".into(), "To lend".into()];
    })
    .unwrap();
    lib.record_open(crate::BookMeta {
        opened_at: 9,
        ..meta
    })
    .unwrap();
    let kept = lib.meta("a").unwrap();
    assert_eq!(kept.opened_at, 9);
    assert_eq!(kept.standing.status.as_deref(), Some("finished"));
    assert_eq!(kept.standing.collections, ["Sea stories", "To lend"]);
    std::fs::remove_dir_all(lib.root()).unwrap();
}

fn logged(at: i64, size: &str) -> crate::LoggedPage {
    crate::LoggedPage {
        at,
        dwell_secs: 30,
        words: 250,
        book: "abc".into(),
        title: "A Book".into(),
        chapter: 2,
        settings: vec![
            ("size".into(), size.into()),
            ("theme".into(), "custom #000000 #ffffff".into()),
        ],
        ..crate::LoggedPage::default()
    }
}

// DoD R2: the log shows a change of settings at the right page, and older lines still read.
#[test]
fn pages_are_logged_with_their_settings() {
    let lib = temp_library("log-settings");
    std::fs::create_dir_all(lib.root()).unwrap();
    let old = "1600000000 0 42 260 abc A Book\n";
    std::fs::write(lib.root().join("reading-log"), old).unwrap();
    let pages = [
        logged(1_700_000_000, "1.00"),
        logged(1_700_000_030, "1.00"),
        logged(1_700_000_060, "1.20"),
    ];
    for page in &pages {
        lib.log_page(page).unwrap();
    }
    let log = lib.reading_log();
    assert_eq!(log.len(), 4);
    assert_eq!((log[0].at, log[0].words), (1_600_000_000, 260));
    assert_eq!(log[1..], pages);
    let sets = std::fs::read_to_string(lib.root().join("log-settings")).unwrap();
    assert_eq!(sets.lines().count(), 2, "each set is written once");
    std::fs::remove_dir_all(lib.root()).unwrap();
}

// DoD R3, R6: friction is kept, and deleting leaves no rows of anything.
#[test]
fn deleting_the_log_leaves_no_rows() {
    let lib = temp_library("delete");
    let f = crate::LoggedFriction {
        at: 5,
        offset: 0,
        kind: "undo".into(),
        book: "abc".into(),
    };
    lib.log_friction(&f).unwrap();
    lib.log_page(&logged(1, "1.00")).unwrap();
    assert_eq!(lib.friction_log(), [f]);
    lib.delete_log().unwrap();
    assert_eq!(lib.reading_log(), []);
    assert_eq!(lib.friction_log(), []);
    assert!(!lib.root().join("log-settings").exists());
    std::fs::remove_dir_all(lib.root()).unwrap();
}

// DoD L10: everything comes back on a fresh install, and restoring twice adds nothing.
#[test]
fn a_backup_restores_onto_a_fresh_library() {
    let lib = temp_library("backup");
    let id = lib.add(b"pretend epub").unwrap();
    let spot = SavedSpot {
        chapter: 1,
        block: 2,
        byte: 3,
    };
    lib.save_spot(&id, spot).unwrap();
    lib.save_highlights(&id, Some("[]")).unwrap();
    lib.save_look(&id, Some("theme=night\n")).unwrap();
    lib.save_prefs("theme=sepia\n").unwrap();
    lib.add_font(b"pretend font").unwrap();
    lib.log_page(&logged(10, "1.00")).unwrap();
    let fresh = temp_library("restore");
    for _ in 0..2 {
        for (name, path) in lib.backup_files() {
            fresh
                .restore_file(&name, &std::fs::read(path).unwrap())
                .unwrap();
        }
    }
    assert_eq!(fresh.ids(), lib.ids());
    assert_eq!(fresh.spot(&id), Some(spot));
    assert_eq!(fresh.highlights(&id), lib.highlights(&id));
    assert_eq!(fresh.look(&id), lib.look(&id));
    assert_eq!(fresh.prefs(), lib.prefs());
    assert_eq!(fresh.fonts(), lib.fonts());
    assert_eq!(fresh.reading_log(), lib.reading_log());
    for name in ["../evil", "books/../../evil", "books/.hidden", "other"] {
        assert!(fresh.restore_file(name, b"x").is_err(), "{name}");
    }
    std::fs::remove_dir_all(lib.root()).unwrap();
    std::fs::remove_dir_all(fresh.root()).unwrap();
}

// Restoring onto a phone that has been read on since keeps both histories, in order.
#[test]
fn restoring_merges_reading_logs() {
    let (old, now) = (temp_library("merge-old"), temp_library("merge-now"));
    old.log_page(&logged(10, "1.00")).unwrap();
    old.log_page(&logged(30, "1.00")).unwrap();
    now.log_page(&logged(20, "1.20")).unwrap();
    for (name, path) in old.backup_files() {
        now.restore_file(&name, &std::fs::read(path).unwrap())
            .unwrap();
    }
    let log = now.reading_log();
    assert_eq!(log.iter().map(|p| p.at).collect::<Vec<_>>(), [10, 20, 30]);
    assert_eq!(log[1].settings[0].1, "1.20");
    std::fs::remove_dir_all(old.root()).unwrap();
    std::fs::remove_dir_all(now.root()).unwrap();
}
