//! Walks a chapter's XHTML and produces blocks: block elements start new blocks, inline
//! elements add styled runs, whitespace collapses as in a browser. Tables are in `table.rs`.

use std::collections::{HashMap, HashSet};

use roxmltree::Node;

use crate::flow::{Place, cfi_path, flow};
use crate::model::{
    Block, BlockContent, BlockRole, BlockStyle, Chapter, ImageWidth, InlineStyle, Position, Row,
    Side, Source, Span, TextAlign,
};
use crate::path::resolve;
use crate::style::{Computed, Display, Styler, WhiteSpace};

const OPS_NS: &str = "http://www.idpf.org/2007/ops";
const XLINK_NS: &str = "http://www.w3.org/1999/xlink";

pub struct Para {
    pub text: String,
    pub spans: Vec<Span>,
    pub style: BlockStyle,
    pub sources: Vec<Source>,
}

pub struct Builder<'s> {
    pub styler: &'s Styler,
    base: String,
    pub blocks: Vec<Block>,
    pub anchors: HashMap<String, Position>,
    notes: HashMap<String, Vec<Block>>,
    /// Ids this chapter links to; only footnotes among them leave the flow.
    linked: HashSet<String>,
    links: Vec<String>,
    drawings: HashMap<String, String>,
    pub para: Option<Para>,
    pending_top: f32,
    pending_break: bool,
    /// Where the current table cell starts in the row's text; inside one, blocks become lines.
    pub cell: Option<usize>,
    /// Images met inside a row, placed after it.
    pub held: Vec<Block>,
}

/// The nearest block ancestor's look, used when text starts a new paragraph, and what the text
/// is inside of.
#[derive(Clone, Copy)]
pub struct BlockCtx {
    pub style: BlockStyle,
    left: f32,
    right: f32,
    /// Index into `Builder::links`, and whether it is a footnote reference.
    link: Option<usize>,
    noteref: bool,
    float: Option<Side>,
    width: ImageWidth,
}

impl BlockCtx {
    fn new(style: BlockStyle) -> Self {
        Self {
            style,
            left: 0.0,
            right: 0.0,
            link: None,
            noteref: false,
            float: None,
            width: ImageWidth::Natural,
        }
    }
}

impl<'s> Builder<'s> {
    pub fn new(styler: &'s Styler, base: &str) -> Self {
        Self {
            styler,
            base: base.to_owned(),
            blocks: Vec::new(),
            anchors: HashMap::new(),
            notes: HashMap::new(),
            linked: HashSet::new(),
            links: Vec::new(),
            drawings: HashMap::new(),
            para: None,
            pending_top: 0.0,
            pending_break: false,
            cell: None,
            held: Vec::new(),
        }
    }

    pub fn build(mut self, root: Node<'_, '_>) -> Chapter {
        let title = root
            .descendants()
            .find(|n| n.has_tag_name_local("title"))
            .and_then(|n| n.text())
            .map(|t| t.trim().to_owned())
            .filter(|t| !t.is_empty());
        self.linked = root
            .descendants()
            .filter(|n| n.has_tag_name_local("a"))
            .filter_map(|n| n.attribute("href")?.strip_prefix('#'))
            .map(str::to_owned)
            .collect();
        let body = root
            .descendants()
            .find(|n| n.has_tag_name_local("body"))
            .unwrap_or(root);
        let root_style = Computed::root();
        let html_style = self.styler.compute(root, &root_style).as_html();
        let body_style = self.styler.compute(body, &html_style).as_body();
        let ctx = BlockCtx::new(block_style(&body_style, BlockRole::Body));
        self.walk_children(body, &body_style, ctx);
        self.flush(0.0);
        Chapter {
            blocks: self.blocks,
            anchors: self.anchors,
            notes: self.notes,
            title,
            drawings: self.drawings,
            ..Chapter::default()
        }
    }

    fn position(&self) -> Position {
        Position {
            block: self.blocks.len(),
            byte: self.para.as_ref().map_or(0, |p| p.text.len()),
        }
    }

    pub fn walk_children(&mut self, node: Node<'_, '_>, c: &Computed, ctx: BlockCtx) {
        for child in node.children() {
            self.walk(child, c, ctx);
        }
    }

    fn walk(&mut self, node: Node<'_, '_>, parent: &Computed, ctx: BlockCtx) {
        if node.is_text() {
            self.push_text(node, parent, ctx);
            return;
        }
        if !node.is_element() {
            return;
        }
        let c = self.styler.compute(node, parent);
        if c.display == Display::None || c.out_of_flow {
            return;
        }
        if let Some(id) = node.attribute("id") {
            let pos = self.position();
            self.anchors.entry(id.to_owned()).or_insert(pos);
        }
        let tag = node.tag_name().name().to_ascii_lowercase();
        let etype = node.attribute((OPS_NS, "type")).unwrap_or_default();
        if tag == "aside"
            && node
                .attribute("id")
                .is_some_and(|id| self.linked.contains(id))
            && etype
                .split_whitespace()
                .any(|t| matches!(t, "footnote" | "endnote" | "rearnote" | "note"))
        {
            self.collect_note(node, parent);
            return;
        }
        match tag.as_str() {
            "br" => return self.push_break(&c, ctx),
            "hr" => {
                self.flush(0.0);
                self.place(Block::new(ctx.style, BlockContent::Rule, Vec::new()));
                return;
            }
            "img" | "image" => return self.push_image(node, &c, ctx),
            "svg" if is_drawing(node) => return self.push_drawing(node, &c, ctx),
            "table" if self.cell.is_none() && self.walk_table(node, &c, ctx) => return,
            _ => {}
        }
        let ctx = self.float_of(node, &c, ctx);
        match c.display {
            Display::Block | Display::ListItem => self.walk_block(node, &tag, &c, ctx),
            Display::TableCell => {
                if self.para.as_ref().is_some_and(|p| !p.text.is_empty()) {
                    self.push_raw("  ·  ", &c.text, None);
                }
                self.walk_children(node, &c, ctx);
            }
            Display::Inline | Display::None => {
                let mut ctx = ctx;
                if tag == "a"
                    && let Some(href) = node.attribute("href")
                {
                    self.links.push(resolve_link(&self.base, href));
                    ctx.link = Some(self.links.len() - 1);
                    ctx.noteref = etype.split_whitespace().any(|t| t == "noteref");
                }
                self.walk_children(node, &c, ctx);
            }
        }
    }

    fn walk_block(&mut self, node: Node<'_, '_>, tag: &str, c: &Computed, ctx: BlockCtx) {
        self.flush(0.0);
        let space = c.space();
        self.pending_top = self.pending_top.max(space[0]);
        self.pending_break |= c.break_before;
        let role = role_of(tag, c);
        let mut inner = BlockCtx {
            style: block_style(c, role),
            left: ctx.left + space[3],
            right: ctx.right + space[1],
            ..ctx
        };
        inner.style.margin_left_em = inner.left;
        inner.style.margin_right_em = inner.right;
        if c.display == Display::ListItem {
            let marker = list_marker(node);
            self.ensure_para(inner);
            self.push_raw(&marker, &c.text, None);
        }
        self.walk_children(node, c, inner);
        self.flush(space[2]);
        self.pending_break |= c.break_after;
    }

    /// Passes a wrapper's float and width down to the image inside it. Only images float: a
    /// wrapper with words of its own stays in the column.
    fn float_of(&self, node: Node<'_, '_>, c: &Computed, mut ctx: BlockCtx) -> BlockCtx {
        if c.float.is_some() || c.width != ImageWidth::Natural {
            let words = node
                .descendants()
                .filter(Node::is_text)
                .any(|t| t.text().is_some_and(|t| !t.trim().is_empty()));
            if !words && self.cell.is_none() {
                ctx.float = c.float.or(ctx.float);
                if c.width != ImageWidth::Natural {
                    ctx.width = c.width;
                }
            }
        }
        ctx
    }

    fn push_image(&mut self, node: Node<'_, '_>, c: &Computed, ctx: BlockCtx) {
        let src = node
            .attribute("src")
            .or_else(|| node.attribute((XLINK_NS, "href")))
            .or_else(|| node.attribute("href"));
        if let Some(src) = src {
            let path = resolve(&self.base, src);
            let alt = node.attribute("alt").unwrap_or_default().to_owned();
            self.push_picture(node, c, ctx, path, alt);
        }
    }

    /// A drawing written into the chapter as `<svg>`: kept as an image of its own source.
    fn push_drawing(&mut self, node: Node<'_, '_>, c: &Computed, ctx: BlockCtx) {
        let Some(source) = node.document().input_text().get(node.range()) else {
            return;
        };
        let mut source = source.to_owned();
        if !source.contains("xmlns=")
            && let Some(at) = source.find("<svg").map(|i| i + 4)
        {
            source.insert_str(at, r#" xmlns="http://www.w3.org/2000/svg""#);
        }
        let label = node
            .children()
            .find(|n| n.has_tag_name_local("title"))
            .and_then(|n| n.text())
            .unwrap_or_default()
            .trim()
            .to_owned();
        let path = format!("{}#drawing-{}.svg", self.base, self.drawings.len());
        self.drawings.insert(path.clone(), source);
        self.push_picture(node, c, ctx, path, label);
    }

    fn push_picture(
        &mut self,
        node: Node<'_, '_>,
        c: &Computed,
        ctx: BlockCtx,
        path: String,
        alt: String,
    ) {
        if self.cell.is_none() {
            self.flush(0.0);
        }
        let mut style = ctx.style;
        style.align = TextAlign::Center;
        style.role = BlockRole::Styled;
        style.break_before |= std::mem::take(&mut self.pending_break);
        style.margin_top_em = style
            .margin_top_em
            .max(std::mem::take(&mut self.pending_top));
        let own_width = c.width != ImageWidth::Natural;
        let content = BlockContent::Image {
            path,
            alt,
            width: if own_width { c.width } else { ctx.width },
            float: c.float.or(ctx.float),
        };
        let source = Source {
            start: 0,
            len: 0,
            path: cfi_path(node).0,
            marks: Vec::new(),
        };
        self.place(Block::new(style, content, vec![source]));
    }

    /// Adds a block that isn't text, or holds it until the table row it is in is done.
    fn place(&mut self, block: Block) {
        if self.cell.is_some() {
            self.held.push(block);
        } else {
            self.blocks.push(block);
        }
    }

    fn collect_note(&mut self, node: Node<'_, '_>, parent: &Computed) {
        let mut sub = Builder::new(self.styler, &self.base);
        let c = self.styler.compute(node, parent);
        let ctx = BlockCtx::new(block_style(&c, BlockRole::Styled));
        sub.walk_children(node, &c, ctx);
        sub.flush(0.0);
        if let Some(id) = node.attribute("id") {
            self.notes.insert(id.to_owned(), sub.blocks);
        }
    }

    fn push_break(&mut self, c: &Computed, ctx: BlockCtx) {
        self.ensure_para(ctx);
        if self.para.as_ref().is_some_and(|p| !p.text.is_empty()) {
            self.trim_space();
            self.push_raw("\n", &c.text, None);
        }
    }

    /// Drops the space a line would end with.
    fn trim_space(&mut self) {
        if let Some(p) = &mut self.para
            && p.text.ends_with(' ')
        {
            p.text.pop();
            if let Some(last) = p.spans.last_mut() {
                last.range.end = p.text.len();
            }
        }
    }

    pub fn ensure_para(&mut self, ctx: BlockCtx) {
        if self.para.is_none() {
            let mut style = ctx.style;
            style.margin_top_em = style.margin_top_em.max(self.pending_top);
            style.break_before |= self.pending_break;
            self.pending_top = 0.0;
            self.pending_break = false;
            self.para = Some(Para {
                text: String::new(),
                spans: Vec::new(),
                style,
                sources: Vec::new(),
            });
        }
    }

    fn push_text(&mut self, node: Node<'_, '_>, c: &Computed, ctx: BlockCtx) {
        let Some(raw) = node.text().filter(|_| !c.hidden) else {
            return;
        };
        let floor = self.cell.unwrap_or(0);
        let text = self.para.as_ref().map_or("", |p| p.text.as_str());
        let at = Place {
            line_start: text.len() <= floor || text.ends_with([' ', '\n']),
            block_start: text.len() <= floor,
        };
        let blank = c.white_space != WhiteSpace::Pre
            && raw.trim_matches([' ', '\n', '\t', '\r']).is_empty();
        if blank && at.line_start {
            return;
        }
        let (path, offset) = cfi_path(node);
        let flowed = flow(raw, c.white_space, c.transform, at, offset);
        if flowed.text.is_empty() {
            return;
        }
        self.ensure_para(ctx);
        let start = self.para.as_ref().map_or(0, |p| p.text.len());
        let link = ctx.link.and_then(|i| self.links.get(i).cloned());
        self.push_raw(&flowed.text, &c.text, link.as_deref());
        if let Some(p) = &mut self.para {
            if ctx.noteref
                && let Some(last) = p.spans.last_mut()
            {
                last.noteref = true;
            }
            p.sources.push(Source {
                start,
                len: flowed.text.len(),
                path,
                marks: flowed.marks,
            });
        }
    }

    pub fn push_raw(&mut self, text: &str, style: &InlineStyle, link: Option<&str>) {
        let Some(p) = &mut self.para else { return };
        let start = p.text.len();
        p.text.push_str(text);
        let end = p.text.len();
        if let Some(last) = p.spans.last_mut()
            && last.style == *style
            && last.link.as_deref() == link
            && last.range.end == start
        {
            last.range.end = end;
            return;
        }
        p.spans.push(Span {
            range: start..end,
            style: *style,
            link: link.map(str::to_owned),
            noteref: false,
        });
    }

    /// Ends the current paragraph. Inside a table cell it ends the line instead.
    pub fn flush(&mut self, margin_bottom: f32) {
        if let Some(start) = self.cell {
            self.trim_space();
            let style = self.para.as_ref().map(|p| p.style.text);
            if let Some(style) = style
                && self
                    .para
                    .as_ref()
                    .is_some_and(|p| p.text.len() > start && !p.text.ends_with('\n'))
            {
                self.push_raw("\n", &style, None);
            }
            return;
        }
        if let Some(block) = self
            .para
            .take()
            .and_then(|p| finish(p, None, margin_bottom))
        {
            self.blocks.push(block);
            return;
        }
        if let Some(last) = self.blocks.last_mut() {
            last.style.margin_bottom_em = last.style.margin_bottom_em.max(margin_bottom);
        }
    }
}

/// A paragraph as a block, its trailing space trimmed; None when it holds nothing.
pub fn finish(mut p: Para, row: Option<Row>, margin_bottom: f32) -> Option<Block> {
    if row.is_none() {
        let trimmed = p.text.trim_end_matches([' ', '\n']).len();
        p.text.truncate(trimmed);
    }
    let end = p.text.len();
    p.spans.retain_mut(|s| {
        s.range.end = s.range.end.min(end);
        s.range.start < s.range.end
    });
    p.sources.retain_mut(|s| {
        s.len = s.len.min(end.saturating_sub(s.start));
        s.len > 0
    });
    if p.text.is_empty() {
        return None;
    }
    p.style.margin_bottom_em = p.style.margin_bottom_em.max(margin_bottom);
    let content = BlockContent::Text {
        text: p.text,
        spans: p.spans,
    };
    Some(Block {
        row,
        ..Block::new(p.style, content, p.sources)
    })
}

/// True for an `<svg>` that draws something itself, rather than wrapping one image (a cover).
fn is_drawing(node: Node<'_, '_>) -> bool {
    node.descendants().filter(Node::is_element).any(|n| {
        matches!(
            n.tag_name().name(),
            "path"
                | "rect"
                | "circle"
                | "ellipse"
                | "line"
                | "polyline"
                | "polygon"
                | "text"
                | "use"
        )
    })
}

pub fn block_style(c: &Computed, role: BlockRole) -> BlockStyle {
    let space = c.space();
    BlockStyle {
        role,
        align: c.align.unwrap_or_default(),
        indent_em: c.indent_em,
        margin_top_em: 0.0,
        margin_bottom_em: 0.0,
        margin_left_em: space[3],
        margin_right_em: space[1],
        break_before: false,
        keep_together: c.keep_together,
        line_height: c.line_height,
        text: c.text,
    }
}

fn role_of(tag: &str, c: &Computed) -> BlockRole {
    match tag {
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => BlockRole::Heading(tag.as_bytes()[1] - b'0'),
        _ if c.white_space == WhiteSpace::Pre => BlockRole::Pre,
        "p" | "div" if matches!(c.align, None | Some(TextAlign::Start | TextAlign::Justify)) => {
            BlockRole::Body
        }
        _ => BlockRole::Styled,
    }
}

fn list_marker(node: Node<'_, '_>) -> String {
    let parent = node.parent_element();
    if parent.is_some_and(|p| p.tag_name().name().eq_ignore_ascii_case("ol")) {
        let start: usize = parent
            .and_then(|p| p.attribute("start"))
            .and_then(|s| s.parse().ok())
            .unwrap_or(1);
        let index = node.prev_sibling_element().map_or(0, |_| {
            std::iter::successors(node.prev_sibling_element(), Node::prev_sibling_element)
                .filter(|s| s.tag_name().name().eq_ignore_ascii_case("li"))
                .count()
        });
        format!("{}. ", start + index)
    } else {
        "• ".to_owned()
    }
}

fn resolve_link(base: &str, href: &str) -> String {
    if href.contains("://") || href.starts_with("mailto:") {
        return href.to_owned();
    }
    match href.split_once('#') {
        Some(("", frag)) => format!("{base}#{frag}"),
        Some((path, frag)) => format!("{}#{frag}", resolve(base, path)),
        None => resolve(base, href),
    }
}

pub trait LocalName {
    fn has_tag_name_local(&self, name: &str) -> bool;
}

impl LocalName for Node<'_, '_> {
    fn has_tag_name_local(&self, name: &str) -> bool {
        self.is_element() && self.tag_name().name().eq_ignore_ascii_case(name)
    }
}
