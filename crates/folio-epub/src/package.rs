//! The package document (OPF): metadata, manifest and spine.

use crate::error::EpubError;
use crate::path::resolve;

/// Book-level metadata from `<metadata>`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Metadata {
    pub title: Option<String>,
    pub creators: Vec<String>,
    pub language: Option<String>,
    pub identifier: Option<String>,
    /// Subject headings, such as "Science fiction".
    pub subjects: Vec<String>,
}

impl Metadata {
    /// Whether the subjects say this is a story, which sets the reading pace assumed before the
    /// reader's own is known (DoD P5). A book that doesn't say is taken as non-fiction.
    #[must_use]
    pub fn is_fiction(&self) -> bool {
        self.subjects.iter().any(|s| {
            let s = s.to_lowercase();
            let not = s.contains("nonfiction") || s.contains("non-fiction");
            !not && ["fiction", "stories", "novel", "drama", "tales"]
                .iter()
                .any(|w| s.contains(w))
        })
    }
}

/// One `<item>` from the manifest, with its href resolved to a container path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestItem {
    pub id: String,
    pub path: String,
    pub media_type: String,
    pub properties: Vec<String>,
}

/// The parsed package document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub metadata: Metadata,
    pub manifest: Vec<ManifestItem>,
    /// Indexes into `manifest`, in reading order. Non-linear items are kept.
    pub spine: Vec<usize>,
    /// The EPUB 3 navigation document, if there is one.
    pub nav: Option<usize>,
    /// The EPUB 2 contents file (NCX), if there is one.
    pub ncx: Option<usize>,
    /// The cover picture, if the package names one.
    pub cover: Option<usize>,
}

impl Package {
    /// Parses an OPF document found at `opf_path` in the container.
    ///
    /// # Errors
    /// When the XML is invalid or the spine names no manifest item.
    pub fn parse(opf: &str, opf_path: &str) -> Result<Self, EpubError> {
        let options = roxmltree::ParsingOptions {
            allow_dtd: true,
            ..roxmltree::ParsingOptions::default()
        };
        let parsed = roxmltree::Document::parse_with_options(opf, options);
        let doc = parsed.map_err(|e| EpubError::Xml {
            path: opf_path.to_owned(),
            message: e.to_string(),
        })?;
        let root = doc.root_element();
        let metadata = child(root, "metadata")
            .map(parse_metadata)
            .unwrap_or_default();
        let manifest: Vec<ManifestItem> = child(root, "manifest")
            .map(|m| {
                m.children()
                    .filter(|n| n.has_tag_name_local("item"))
                    .filter_map(|n| {
                        Some(ManifestItem {
                            id: n.attribute("id")?.to_owned(),
                            path: resolve(opf_path, n.attribute("href")?),
                            media_type: n.attribute("media-type").unwrap_or_default().to_owned(),
                            properties: n
                                .attribute("properties")
                                .map(|p| p.split_whitespace().map(str::to_owned).collect())
                                .unwrap_or_default(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let spine: Vec<usize> = child(root, "spine")
            .map(|s| {
                s.children()
                    .filter(|n| n.has_tag_name_local("itemref"))
                    .filter_map(|n| n.attribute("idref"))
                    .filter_map(|idref| manifest.iter().position(|item| item.id == idref))
                    .collect()
            })
            .unwrap_or_default();
        if spine.is_empty() {
            return Err(EpubError::NoSpine);
        }
        let nav = manifest
            .iter()
            .position(|i| i.properties.iter().any(|p| p == "nav"));
        let ncx = manifest
            .iter()
            .position(|i| i.media_type == "application/x-dtbncx+xml");
        let cover = cover_item(root, &manifest);
        Ok(Self {
            metadata,
            manifest,
            spine,
            nav,
            ncx,
            cover,
        })
    }

    pub fn spine_item(&self, index: usize) -> Option<&ManifestItem> {
        self.spine.get(index).and_then(|&i| self.manifest.get(i))
    }

    pub fn spine_len(&self) -> usize {
        self.spine.len()
    }
}

/// The `full-path` of the first rootfile in `META-INF/container.xml`.
pub fn rootfile_path(container: &str) -> Result<String, EpubError> {
    let doc = roxmltree::Document::parse(container).map_err(|e| EpubError::Xml {
        path: "META-INF/container.xml".to_owned(),
        message: e.to_string(),
    })?;
    doc.descendants()
        .filter(|n| n.has_tag_name_local("rootfile"))
        .find_map(|n| n.attribute("full-path"))
        .map(str::to_owned)
        .ok_or(EpubError::NoRootfile)
}

fn parse_metadata(node: roxmltree::Node<'_, '_>) -> Metadata {
    let texts = |name: &str| -> Vec<String> {
        node.children()
            .filter(|n| n.has_tag_name_local(name))
            .filter_map(|n| n.text())
            .map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|t| !t.is_empty())
            .collect()
    };
    Metadata {
        title: texts("title").into_iter().next(),
        creators: texts("creator"),
        language: texts("language").into_iter().next(),
        identifier: texts("identifier").into_iter().next(),
        subjects: texts("subject"),
    }
}

/// The cover: marked in an EPUB 3 manifest, named by a `<meta name="cover">` in an EPUB 2 one.
fn cover_item(root: roxmltree::Node<'_, '_>, manifest: &[ManifestItem]) -> Option<usize> {
    let is_image = |i: &ManifestItem| i.media_type.starts_with("image/");
    let marked = manifest
        .iter()
        .position(|i| is_image(i) && i.properties.iter().any(|p| p == "cover-image"));
    marked
        .or_else(|| {
            let named = root
                .descendants()
                .filter(|n| n.has_tag_name_local("meta"))
                .find(|n| n.attribute("name") == Some("cover"))?
                .attribute("content")?;
            manifest
                .iter()
                .position(|i| is_image(i) && (i.id == named || i.path.ends_with(named)))
        })
        .or_else(|| {
            manifest
                .iter()
                .position(|i| is_image(i) && i.id.to_ascii_lowercase().contains("cover"))
        })
}

fn child<'a, 'i>(node: roxmltree::Node<'a, 'i>, name: &str) -> Option<roxmltree::Node<'a, 'i>> {
    node.children().find(|n| n.has_tag_name_local(name))
}

pub trait LocalName {
    fn has_tag_name_local(&self, name: &str) -> bool;
}

impl LocalName for roxmltree::Node<'_, '_> {
    fn has_tag_name_local(&self, name: &str) -> bool {
        self.is_element() && self.tag_name().name() == name
    }
}
