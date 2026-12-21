//! Folio's screens, as Rune views. Under `rune dev`, edits to function bodies here patch live.

mod home;
mod style;

use folio_core::ThemeMode;
use rune::{Cx, El};

/// Everything the UI draws from.
#[derive(Debug, Default)]
pub struct State {
    pub theme: ThemeMode,
    /// The last book Android asked us to open (a `content://` or `file://` URI).
    pub opened: Option<String>,
}

impl State {
    /// Called when Android hands the app a file (DoD L7).
    pub fn open_url(&mut self, url: &str) {
        self.opened = Some(url.to_owned());
    }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    home::view(s, cx)
}

#[cfg(test)]
mod tests;
