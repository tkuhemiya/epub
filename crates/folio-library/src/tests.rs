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
