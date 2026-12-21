//! Opening a book from its bytes: metadata, every chapter parsed, image sizes.

use std::collections::HashMap;
use std::io::Cursor;

use folio_doc::{Chapter, Styling, parse_chapter};
use folio_epub::Epub;

use crate::images::image_size;

/// A parsed book, ready for the reader.
#[derive(Debug, Clone)]
pub struct LoadedBook {
    pub title: String,
    pub authors: Vec<String>,
    pub chapters: Vec<Chapter>,
    /// Pixel sizes of the images chapters refer to.
    pub images: HashMap<String, (u32, u32)>,
    /// Chapters that couldn't be parsed, with why; they show as empty.
    pub problems: Vec<String>,
}

/// Parses a whole book. A chapter that fails to parse becomes empty rather than failing the
/// book, and is listed in `problems`.
///
/// # Errors
/// When the container or its package document can't be read.
pub fn load(bytes: Vec<u8>, styling: Styling) -> Result<LoadedBook, String> {
    let mut book = Epub::open(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let package = book.package().clone();
    let title = package
        .metadata
        .title
        .clone()
        .unwrap_or_else(|| "Untitled".to_owned());
    let mut chapters = Vec::with_capacity(package.spine_len());
    let mut problems = Vec::new();
    let mut images = HashMap::new();
    for i in 0..package.spine_len() {
        let Some(item) = package.spine_item(i) else {
            continue;
        };
        let parsed = book
            .spine_item(i)
            .map_err(|e| e.to_string())
            .and_then(|bytes| {
                let xhtml = String::from_utf8_lossy(&bytes).into_owned();
                let mut css = |p: &str| {
                    book.resource(p)
                        .ok()
                        .map(|b| String::from_utf8_lossy(&b).into_owned())
                };
                parse_chapter(&xhtml, &item.path, styling, &mut css).map_err(|e| e.to_string())
            });
        let chapter = parsed.unwrap_or_else(|e| {
            problems.push(format!("{}: {e}", item.path));
            Chapter::default()
        });
        for block in &chapter.blocks {
            if let folio_doc::BlockContent::Image { path, .. } = &block.content
                && !images.contains_key(path)
                && let Some(size) = book.resource(path).ok().as_deref().and_then(image_size)
            {
                images.insert(path.clone(), size);
            }
        }
        chapters.push(chapter);
    }
    Ok(LoadedBook {
        title,
        authors: package.metadata.creators.clone(),
        chapters,
        images,
        problems,
    })
}
