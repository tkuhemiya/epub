//! The manifest carries DoD promises, so tests hold it to them.

const MANIFEST: &str = include_str!("../AndroidManifest.xml");

#[test]
fn the_app_cannot_reach_the_network() {
    // DoD L9: fully local. No permission means no network, whatever the code does.
    assert!(!MANIFEST.contains("android.permission.INTERNET"));
    assert!(!MANIFEST.contains("ACCESS_NETWORK_STATE"));
}

#[test]
fn tapping_an_epub_opens_the_app() {
    // DoD L7: My Files sends ACTION_VIEW with the EPUB type, or a generic type for .epub names.
    assert!(MANIFEST.contains(r#"android:name="android.intent.action.VIEW""#));
    assert!(MANIFEST.contains(r#"android:mimeType="application/epub+zip""#));
    assert!(MANIFEST.contains(r#"android:mimeType="application/octet-stream""#));
    assert!(MANIFEST.contains(r#"android:scheme="content""#));
}

#[test]
fn a_second_book_reuses_the_running_app() {
    // Without singleTask, each tapped file would stack a new copy of the app.
    assert!(MANIFEST.contains(r#"android:launchMode="singleTask""#));
}

#[test]
fn the_activity_copies_content_uris() {
    // DoD L7: RuneActivity cannot read content://; FolioActivity copies then opens.
    assert!(MANIFEST.contains(r#"android:name="app.folio.FolioActivity""#));
}

#[test]
fn the_only_permission_is_do_not_disturb() {
    // DoD A2, A4, L9: nothing else, so nothing to send notifications or data with.
    let asked: Vec<&str> = MANIFEST.split("<uses-permission").skip(1).collect();
    assert_eq!(asked.len(), 1);
    assert!(asked[0].contains("android.permission.ACCESS_NOTIFICATION_POLICY"));
}
