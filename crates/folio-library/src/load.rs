//! Opening a book: metadata, chapter parsing (with CSS caching), header-only image sizes.

use std::collections::HashMap;
use std::io::{Cursor, Read, Seek};

use folio_doc::{Chapter, Styling, parse_chapter};
use folio_epub::Epub;

use crate::images::image_size;

/// Header prefix size for fast PNG/GIF/JPEG dimension probing without full decompression.
const IMAGE_HEADER_PREFIX: usize = 65_536;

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

/// Parses a whole book from raw bytes.
///
/// # Errors
/// When the container or its package document can't be read.
pub fn load(bytes: Vec<u8>, styling: Styling) -> Result<LoadedBook, String> {
    let mut book = Epub::open(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    Ok(load_epub(&mut book, styling))
}

/// Parses one spine chapter (with shared CSS caching) and probes image sizes referenced by it.
/// Returns `(chapter, image_sizes, optional_error_message)`.
pub fn load_chapter<R: Read + Seek, S: std::hash::BuildHasher>(
    book: &mut Epub<R>,
    index: usize,
    styling: Styling,
    css_cache: &mut HashMap<String, Option<String>, S>,
) -> (Chapter, HashMap<String, (u32, u32)>, Option<String>) {
    let Some(path) = book.package().spine_item(index).map(|i| i.path.clone()) else {
        return (Chapter::default(), HashMap::new(), None);
    };
    let parsed = book
        .spine_item(index)
        .map_err(|e| e.to_string())
        .and_then(|bytes| {
            let xhtml = String::from_utf8_lossy(&bytes).into_owned();
            let mut css = |p: &str| {
                if let Some(cached) = css_cache.get(p) {
                    return cached.clone();
                }
                let loaded = book
                    .resource(p)
                    .ok()
                    .map(|b| String::from_utf8_lossy(&b).into_owned());
                css_cache.insert(p.to_owned(), loaded.clone());
                loaded
            };
            parse_chapter(&xhtml, &path, styling, &mut css).map_err(|e| e.to_string())
        });
    let (chapter, problem) = match parsed {
        Ok(c) => (c, None),
        Err(e) => (Chapter::default(), Some(format!("{path}: {e}"))),
    };
    // Drawings written into the text are their own files.
    let mut images: HashMap<String, (u32, u32)> = chapter
        .drawings
        .iter()
        .filter_map(|(path, svg)| Some((path.clone(), image_size(svg.as_bytes())?)))
        .collect();
    for block in &chapter.blocks {
        if let folio_doc::BlockContent::Image { path: img_path, .. } = &block.content
            && !images.contains_key(img_path)
            && let Some(size) = probe_image_size(book, img_path)
        {
            images.insert(img_path.clone(), size);
        }
    }
    (chapter, images, problem)
}

/// Parses a whole book from an already-open [`Epub`], avoiding a second ZIP open or buffer clone.
/// Stylesheets are cached across chapters, and image headers are probed without decompressing
/// entire plates (DoD L1, Q3).
pub fn load_epub<R: Read + Seek>(book: &mut Epub<R>, styling: Styling) -> LoadedBook {
    let package = book.package().clone();
    let title = package
        .metadata
        .title
        .clone()
        .unwrap_or_else(|| "Untitled".to_owned());
    let mut chapters = Vec::with_capacity(package.spine_len());
    let mut problems = Vec::new();
    let mut images = HashMap::new();
    let mut css_cache: HashMap<String, Option<String>> = HashMap::new();
    for i in 0..package.spine_len() {
        if package.spine_item(i).is_none() {
            continue;
        }
        let (chapter, ch_images, problem) = load_chapter(book, i, styling, &mut css_cache);
        if let Some(p) = problem {
            problems.push(p);
        }
        for (k, v) in ch_images {
            images.entry(k).or_insert(v);
        }
        chapters.push(chapter);
    }
    LoadedBook {
        title,
        authors: package.metadata.creators.clone(),
        chapters,
        images,
        problems,
    }
}

fn probe_image_size<R: Read + Seek>(book: &mut Epub<R>, path: &str) -> Option<(u32, u32)> {
    let prefix = book.resource_prefix(path, IMAGE_HEADER_PREFIX).ok()?;
    if let Some(size) = image_size(&prefix) {
        return Some(size);
    }
    // Unusual JPEGs with large EXIF/APP segments past 64 KB fall back to full read.
    if prefix.starts_with(&[0xFF, 0xD8]) && prefix.len() == IMAGE_HEADER_PREFIX {
        return book.resource(path).ok().as_deref().and_then(image_size);
    }
    None
}
