//! Opens an EPUB 2 or 3 file and exposes its package: metadata, manifest, spine, and the raw bytes
//! of each resource. Layout and rendering live elsewhere; this crate only reads the container.
//! Reference: ~/code/OSS/readium-kotlin-toolkit (streamer) and the EPUB 3.3 spec.

mod error;
mod package;
mod path;
mod toc;

use std::io::{Read, Seek};

pub use error::EpubError;
pub use package::{ManifestItem, Metadata, Package};
pub use toc::TocEntry;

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

    /// Uncompressed byte size of each spine item from the ZIP central directory (no decompression).
    pub fn spine_sizes(&mut self) -> Vec<usize> {
        let len = self.package.spine_len();
        let mut sizes = Vec::with_capacity(len);
        for i in 0..len {
            let size = self
                .package
                .spine_item(i)
                .and_then(|item| self.archive.by_name(&item.path).ok())
                .map_or(0, |f| usize::try_from(f.size()).unwrap_or(0));
            sizes.push(size);
        }
        sizes
    }

    /// Raw bytes of the resource at a container path (as stored in `ManifestItem::path`).
    ///
    /// # Errors
    /// When no entry has that path, or it can't be read.
    pub fn resource(&mut self, path: &str) -> Result<Vec<u8>, EpubError> {
        read_bytes(&mut self.archive, path)
    }

    /// At most the first `limit` bytes of a resource (e.g. image header probing without
    /// decompressing multi-megabyte plates).
    ///
    /// # Errors
    /// When no entry has that path, or it can't be read.
    pub fn resource_prefix(&mut self, path: &str, limit: usize) -> Result<Vec<u8>, EpubError> {
        let file = self
            .archive
            .by_name(path)
            .map_err(|_| EpubError::Missing(path.to_owned()))?;
        let cap = usize::try_from(file.size()).unwrap_or(limit).min(limit);
        let mut bytes = Vec::with_capacity(cap);
        file.take(limit as u64)
            .read_to_end(&mut bytes)
            .map_err(EpubError::Io)?;
        Ok(bytes)
    }

    /// The table of contents: the EPUB 3 navigation document's, else the EPUB 2 NCX's. Empty
    /// when the book has neither.
    pub fn toc(&mut self) -> Vec<TocEntry> {
        [self.package.nav, self.package.ncx]
            .into_iter()
            .flatten()
            .find_map(|i| {
                let path = self.package.manifest.get(i)?.path.clone();
                let source = read_text(&mut self.archive, &path).ok()?;
                let entries = toc::parse(&source, &path);
                (!entries.is_empty()).then_some(entries)
            })
            .unwrap_or_default()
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
    let cap = usize::try_from(file.size()).unwrap_or(0);
    let mut bytes = Vec::with_capacity(cap);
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
