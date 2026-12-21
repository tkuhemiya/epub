//! Folio's domain model. Pure Rust, std only: no I/O, no UI, no platform code.
//! The fence (`cargo xtask fence`) refuses any dependency here.

pub mod activity;
pub mod catalog;
pub mod friction;
pub mod highlight;
pub mod history;
pub mod light;
pub mod locator;
pub mod pace;
pub mod palette;
pub mod settings;
pub mod sun;
pub mod typography;

pub use activity::{Shade, ShadeScale, active_seconds};
pub use catalog::{Sort, Status};
pub use friction::{Friction, TurnWatch};
pub use highlight::{Highlight, Marker};
pub use history::{Day, History, PageRead, Session, Summary, local_day, sessions, weekday};
pub use light::{Clock, Light, Schedule};
pub use locator::Locator;
pub use palette::{Palette, Rgb, ThemeMode};
pub use settings::{Controls, Formatting, Look, Orientation, Quiet, Settings};
pub use typography::{Align, Face, ImportedFace, ParagraphStyle, Typography};
