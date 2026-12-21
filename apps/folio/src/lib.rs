//! Wires folio-ui into a Rune app. Android loads this as `libfolio.so`; `main.rs` runs it on desktop.

use folio_core::ThemeMode;
use folio_ui::State;
use rune::{App, AppSpec};

/// Logical size of a Galaxy S24 FE screen in dp, used for the desktop window and snapshots.
pub const S24_FE: (f32, f32) = (412.0, 892.0);

pub fn spec() -> AppSpec<State> {
    AppSpec {
        scenes: &[
            ("light", |s| s.theme = ThemeMode::Light),
            ("dark", |s| s.theme = ThemeMode::Dark),
            ("sepia", |s| s.theme = ThemeMode::Sepia),
            ("oled", |s| s.theme = ThemeMode::OledBlack),
            ("opened", |s| {
                s.open_url("content://media/external/file/42/book.epub");
            }),
        ],
        ..AppSpec::new("Folio", S24_FE, State::default, folio_ui::view)
    }
}

pub fn start() {
    App::new(spec())
        .on_open_url(|s, url, _| {
            s.open_url(url);
        })
        .run();
}

rune::android_main!(start);

#[cfg(test)]
mod manifest_tests;
