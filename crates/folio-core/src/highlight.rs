//! Highlights and notes (DoD H1–H3). The place is an EPUB CFI, so a highlight stays on its words
//! whatever the font, size or theme (H2).

/// Marker colours, soft enough to read through in every theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Marker {
    #[default]
    Yellow,
    Green,
    Blue,
    Pink,
}

impl Marker {
    pub const ALL: [Self; 4] = [Self::Yellow, Self::Green, Self::Blue, Self::Pink];

    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Blue => "blue",
            Self::Pink => "pink",
        }
    }

    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.id() == id)
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Yellow => "Yellow",
            Self::Green => "Green",
            Self::Blue => "Blue",
            Self::Pink => "Pink",
        }
    }

    #[must_use]
    pub const fn rgb(self) -> crate::Rgb {
        match self {
            Self::Yellow => crate::Rgb(0xF2, 0xC1, 0x2E),
            Self::Green => crate::Rgb(0x5F, 0xB8, 0x6A),
            Self::Blue => crate::Rgb(0x4F, 0x9D, 0xDE),
            Self::Pink => crate::Rgb(0xE0, 0x6C, 0x9A),
        }
    }
}

/// A highlighted passage, with an optional note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Highlight {
    /// `epubcfi(...)` of the first character, and of just past the last one.
    pub start: String,
    pub end: String,
    /// Spine index of the chapter, and its title, for lists and exports.
    pub chapter: usize,
    pub chapter_title: String,
    pub text: String,
    pub note: String,
    pub marker: Marker,
    /// Unix seconds when it was made.
    pub at: i64,
}

/// Highlights as Markdown (H3): grouped by chapter, in reading order.
#[must_use]
pub fn to_markdown(title: &str, author: &str, highlights: &[Highlight]) -> String {
    let mut out = String::new();
    let mut say = |parts: &[&str]| out.extend(parts.iter().copied());
    say(&["# ", title, "\n"]);
    if !author.is_empty() {
        say(&["\n", author, "\n"]);
    }
    let mut chapter = None;
    for h in highlights {
        if chapter != Some(h.chapter) {
            chapter = Some(h.chapter);
            let number = format!("Chapter {}", h.chapter + 1);
            let name = if h.chapter_title.is_empty() {
                &number
            } else {
                &h.chapter_title
            };
            say(&["\n## ", name, "\n"]);
        }
        say(&["\n"]);
        for line in h.text.lines() {
            say(&["> ", line, "\n"]);
        }
        if !h.note.is_empty() {
            say(&["\n", &h.note, "\n"]);
        }
        say(&["\n`", &h.start, "` (", h.marker.id(), ")\n"]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Highlight, Marker, to_markdown};

    // DoD H3: book, chapter and location are all in the export.
    #[test]
    fn markdown_names_the_book_chapter_and_place() {
        let h = Highlight {
            start: "epubcfi(/6/4!/4/2/1:0)".into(),
            end: "epubcfi(/6/4!/4/2/1:9)".into(),
            chapter: 1,
            chapter_title: "Letter I".into(),
            text: "You will\nrejoice".into(),
            note: "Opening line".into(),
            marker: Marker::Blue,
            at: 0,
        };
        let md = to_markdown("Frankenstein", "Mary Shelley", &[h]);
        for part in [
            "# Frankenstein",
            "Mary Shelley",
            "## Letter I",
            "> You will\n> rejoice",
            "Opening line",
            "epubcfi(/6/4!/4/2/1:0)",
            "blue",
        ] {
            assert!(md.contains(part), "no {part:?} in {md}");
        }
    }
}
