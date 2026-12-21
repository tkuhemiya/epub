//! Default page and type settings (DoD T1–T10). The numbers come from docs/research/02-typography.md.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    /// Ragged right: the phone default (T7).
    #[default]
    Left,
    /// Justified, which always turns hyphenation on.
    Justify,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParagraphStyle {
    /// First-line indent in em, no extra space between paragraphs.
    Indent(f32),
    /// Space between paragraphs in lines, no indent.
    Spaced(f32),
}

/// The bundled text faces (DoD T11). Sizes are matched by x-height, so switching keeps the
/// perceived size (T3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Face {
    /// Low-contrast serif drawn for reading on screens. The default.
    #[default]
    Literata,
    /// Transitional serif with optical sizes.
    SourceSerif,
    /// High-contrast old-style serif.
    Garamond,
    /// Humanist sans.
    SourceSans,
    /// Neo-grotesque sans, close to phone system faces.
    Inter,
    /// Sans drawn for low-vision legibility: distinct letterforms, open counters.
    Atkinson,
}

impl Face {
    pub const ALL: [Face; 6] = [
        Face::Literata,
        Face::SourceSerif,
        Face::Garamond,
        Face::SourceSans,
        Face::Inter,
        Face::Atkinson,
    ];

    /// What the menu calls it.
    pub const fn label(self) -> &'static str {
        match self {
            Face::Literata => "Literata",
            Face::SourceSerif => "Source Serif",
            Face::Garamond => "Garamond",
            Face::SourceSans => "Source Sans",
            Face::Inter => "Inter",
            Face::Atkinson => "Atkinson",
        }
    }

    /// The family name inside the font file.
    pub const fn family(self) -> &'static str {
        match self {
            Face::Literata => "Literata",
            Face::SourceSerif => "Source Serif 4",
            Face::Garamond => "EB Garamond",
            Face::SourceSans => "Source Sans 3",
            Face::Inter => "Inter",
            Face::Atkinson => "Atkinson Hyperlegible Next",
        }
    }

    /// A short stable name, for keys and settings.
    pub const fn id(self) -> &'static str {
        match self {
            Face::Literata => "literata",
            Face::SourceSerif => "source-serif",
            Face::Garamond => "garamond",
            Face::SourceSans => "source-sans",
            Face::Inter => "inter",
            Face::Atkinson => "atkinson",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|face| face.id() == id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Typography {
    pub face: Face,
    /// On-screen x-height in millimetres (T1).
    pub x_height_mm: f32,
    /// Unitless line height (T4).
    pub line_height: f32,
    /// Characters per line the layout aims for (T5).
    pub target_cpl: u16,
    /// Above this, the layout widens margins or adds a column (T5).
    pub max_cpl: u16,
    pub align: Align,
    pub paragraph: ParagraphStyle,
    /// Side margin as a fraction of page width (T10).
    pub margin_fraction: f32,
    pub letter_spacing_em: f32,
    pub word_spacing_em: f32,
    pub bionic: bool,
    /// Optical body weight. Dark and Night use 440 so light ink doesn't look thin (V4).
    pub body_weight: u16,
}

impl Typography {
    pub const LINE_HEIGHT_RANGE: (f32, f32) = (1.2, 2.0);
    pub const LETTER_SPACING_RANGE: (f32, f32) = (0.0, 0.35);

    /// Sets letter spacing within range; word spacing never falls below it (T6).
    #[must_use]
    pub fn with_letter_spacing(mut self, em: f32) -> Self {
        let (lo, hi) = Self::LETTER_SPACING_RANGE;
        self.letter_spacing_em = em.clamp(lo, hi);
        self.word_spacing_em = self.word_spacing_em.max(self.letter_spacing_em);
        self
    }

    #[must_use]
    pub fn with_line_height(mut self, line_height: f32) -> Self {
        let (lo, hi) = Self::LINE_HEIGHT_RANGE;
        self.line_height = line_height.clamp(lo, hi);
        self
    }

    /// Pixels for the configured x-height at a screen density in dots per inch.
    pub fn x_height_px(&self, dpi: f32) -> f32 {
        self.x_height_mm * dpi / 25.4
    }
}

impl Default for Typography {
    fn default() -> Self {
        Self {
            face: Face::Literata,
            x_height_mm: 1.5,
            line_height: 1.45,
            target_cpl: 60,
            max_cpl: 75,
            align: Align::Left,
            paragraph: ParagraphStyle::Indent(1.2),
            margin_fraction: 0.05,
            letter_spacing_em: 0.0,
            word_spacing_em: 0.0,
            bionic: false,
            body_weight: 400,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Typography;

    #[test]
    fn default_x_height_on_the_s24_fe_is_about_23_px() {
        let px = Typography::default().x_height_px(385.0);
        assert!((22.0..24.0).contains(&px), "got {px}");
    }

    #[test]
    fn word_spacing_follows_letter_spacing_up() {
        let t = Typography::default().with_letter_spacing(0.12);
        assert!(t.word_spacing_em >= t.letter_spacing_em);
    }

    #[test]
    fn line_height_stays_in_range() {
        assert_eq!(Typography::default().with_line_height(0.8).line_height, 1.2);
        assert_eq!(Typography::default().with_line_height(3.0).line_height, 2.0);
    }

    #[test]
    fn defaults_keep_bionic_off_and_text_ragged() {
        let t = Typography::default();
        assert!(!t.bionic);
        assert_eq!(t.align, super::Align::Left);
    }

    #[test]
    fn face_ids_round_trip() {
        use super::Face;
        for face in Face::ALL {
            assert_eq!(Face::from_id(face.id()), Some(face));
        }
        assert_eq!(Face::from_id("comic-sans"), None);
    }
}
