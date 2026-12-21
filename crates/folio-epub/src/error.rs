use std::fmt;

/// Why an EPUB couldn't be read.
#[derive(Debug)]
pub enum EpubError {
    Zip(zip::result::ZipError),
    Io(std::io::Error),
    Missing(String),
    NotUtf8(String),
    Xml { path: String, message: String },
    NoRootfile,
    NoSpine,
    SpineOutOfRange(usize),
}

impl fmt::Display for EpubError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Zip(e) => write!(f, "not a readable zip file: {e}"),
            Self::Io(e) => write!(f, "read failed: {e}"),
            Self::Missing(path) => write!(f, "missing file in the EPUB: {path}"),
            Self::NotUtf8(path) => write!(f, "{path} is not UTF-8 text"),
            Self::Xml { path, message } => write!(f, "{path} is not valid XML: {message}"),
            Self::NoRootfile => write!(f, "container.xml names no package document"),
            Self::NoSpine => write!(f, "the package has no readable spine"),
            Self::SpineOutOfRange(i) => write!(f, "spine has no item {i}"),
        }
    }
}

impl std::error::Error for EpubError {}
