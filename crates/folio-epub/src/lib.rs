//! Opens an EPUB 2 or 3 file and exposes its package: metadata, manifest, spine, and the raw bytes
//! of each resource. Layout and rendering live elsewhere; this crate only reads the container.
//! Reference: ~/code/OSS/readium-kotlin-toolkit (streamer) and the EPUB 3.3 spec.

mod error;
mod package;
mod path;

use std::io::{Read, Seek};

pub use error::EpubError;
pub use package::{ManifestItem, Metadata, Package};

/// An open EPUB file.
pub struct Epub<R: Read + Seek> {
    archive: zip::ZipArchive<R>,
    package: Package,
}

impl<R: Read + Seek> Epub<R> {
    /// Reads `META-INF/container.xml` and the package document it points to.
    ///
    /// # Errors
    /// When the file isn't a zip, or its container or package document is missing or invalid.
    pub fn open(reader: R) -> Result<Self, EpubError> {
        let mut archive = zip::ZipArchive::new(reader).map_err(EpubError::Zip)?;
        let container = read_text(&mut archive, "META-INF/container.xml")?;
        let opf_path = package::rootfile_path(&container)?;
        let opf = read_text(&mut archive, &opf_path)?;
        let package = Package::parse(&opf, &opf_path)?;
        Ok(Self { archive, package })
    }

    pub fn package(&self) -> &Package {
        &self.package
    }

    /// Raw bytes of the resource at a container path (as stored in `ManifestItem::path`).
    ///
    /// # Errors
    /// When no entry has that path, or it can't be read.
    pub fn resource(&mut self, path: &str) -> Result<Vec<u8>, EpubError> {
        read_bytes(&mut self.archive, path)
    }

    /// Raw bytes of the spine item at `index`, in reading order.
    ///
    /// # Errors
    /// When `index` is past the end of the spine, or the item can't be read.
    pub fn spine_item(&mut self, index: usize) -> Result<Vec<u8>, EpubError> {
        let path = self
            .package
            .spine_item(index)
            .map(|item| item.path.clone())
            .ok_or(EpubError::SpineOutOfRange(index))?;
        self.resource(&path)
    }
}

fn read_bytes<R: Read + Seek>(
    archive: &mut zip::ZipArchive<R>,
    path: &str,
) -> Result<Vec<u8>, EpubError> {
    let mut file = archive
        .by_name(path)
        .map_err(|_| EpubError::Missing(path.to_owned()))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(EpubError::Io)?;
    Ok(bytes)
}

fn read_text<R: Read + Seek>(
    archive: &mut zip::ZipArchive<R>,
    path: &str,
) -> Result<String, EpubError> {
    String::from_utf8(read_bytes(archive, path)?).map_err(|_| EpubError::NotUtf8(path.to_owned()))
}

#[cfg(test)]
mod tests;
