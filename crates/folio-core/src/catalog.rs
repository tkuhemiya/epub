//! How the library is sorted, and where each book stands (DoD L8).

/// Whether a book is waiting, under way or done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Status {
    #[default]
    ToRead,
    Reading,
    Finished,
}

impl Status {
    pub const ALL: [Self; 3] = [Self::ToRead, Self::Reading, Self::Finished];

    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::ToRead => "to-read",
            Self::Reading => "reading",
            Self::Finished => "finished",
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ToRead => "To read",
            Self::Reading => "Reading",
            Self::Finished => "Finished",
        }
    }

    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }

    /// What the progress says, for a book you haven't marked yourself.
    #[must_use]
    pub const fn from_percent(percent: u8) -> Self {
        match percent {
            0 => Self::ToRead,
            1..=98 => Self::Reading,
            _ => Self::Finished,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sort {
    /// Most recently opened first.
    #[default]
    Recent,
    Title,
    Author,
    /// Furthest read first.
    Progress,
}

impl Sort {
    pub const ALL: [Self; 4] = [Self::Recent, Self::Title, Self::Author, Self::Progress];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Recent => "Recent",
            Self::Title => "Title",
            Self::Author => "Author",
            Self::Progress => "Progress",
        }
    }

    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Recent => "recent",
            Self::Title => "title",
            Self::Author => "author",
            Self::Progress => "progress",
        }
    }
}
