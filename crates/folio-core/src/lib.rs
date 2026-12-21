//! Folio's domain model. Pure Rust, std only: no I/O, no UI, no platform code.
//! The fence (`cargo xtask fence`) refuses any dependency here.

pub mod activity;
pub mod history;
pub mod locator;
pub mod palette;
pub mod typography;

pub use activity::{Shade, ShadeScale, active_seconds};
pub use history::{Day, History, PageRead, Session, Summary, local_day, sessions, weekday};
pub use locator::Locator;
pub use palette::{Palette, Rgb, ThemeMode};
pub use typography::{Align, Face, ParagraphStyle, Typography};
