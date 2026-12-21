//! Walks a chapter's XHTML and produces blocks: block elements start new blocks, inline
//! elements add styled runs, whitespace collapses as in a browser.

use std::collections::HashMap;

use roxmltree::Node;

use crate::model::{
    Block, BlockContent, BlockRole, BlockStyle, Chapter, InlineStyle, Position, Span, TextAlign,
};
use crate::path::resolve;
use crate::style::{Computed, Display, Styler, Transform, WhiteSpace};

const OPS_NS: &str = "http://www.idpf.org/2007/ops";
const XLINK_NS: &str = "http://www.w3.org/1999/xlink";

struct Para {
    text: String,
    spans: Vec<Span>,
    style: BlockStyle,
}

pub struct Builder<'s> {
    styler: &'s Styler,
    base: String,
    blocks: Vec<Block>,
    anchors: HashMap<String, Position>,
    notes: HashMap<String, Vec<Block>>,
    para: Option<Para>,
    pending_top: f32,
    pending_break: bool,
}

/// The nearest block ancestor's look, used when text starts a new paragraph.
#[derive(Clone, Copy)]
struct BlockCtx {
    style: BlockStyle,
    left: f32,
    right: f32,
}

impl<'s> Builder<'s> {
    pub fn new(styler: &'s Styler, base: &str) -> Self {
        Self {
            styler,
            base: base.to_owned(),
            blocks: Vec::new(),
            anchors: HashMap::new(),
            notes: HashMap::new(),
            para: None,
            pending_top: 0.0,
            pending_break: false,
        }
    }

    pub fn build(mut self, root: Node<'_, '_>) -> Chapter {
        let title = root
            .descendants()
            .find(|n| n.has_tag_name_local("title"))
            .and_then(|n| n.text())
            .map(|t| t.trim().to_owned())
            .filter(|t| !t.is_empty());
        let body = root
            .descendants()
            .find(|n| n.has_tag_name_local("body"))
            .unwrap_or(root);
        let root_style = Computed::root();
        let html_style = self.styler.compute(root, &root_style);
        let body_style = self.styler.compute(body, &html_style);
        let ctx = BlockCtx {
            style: block_style(&body_style, BlockRole::Body),
            left: 0.0,
            right: 0.0,
        };
        for child in body.children() {
            self.walk(child, &body_style, ctx);
        }
        self.flush(0.0);
        Chapter {
            blocks: self.blocks,
            anchors: self.anchors,
            notes: self.notes,
            title,
        }
    }

    fn position(&self) -> Position {
        match &self.para {
            Some(p) => Position {
                block: self.blocks.len(),
                byte: p.text.len(),
            },
            None => Position {
                block: self.blocks.len(),
                byte: 0,
            },
        }
    }

    fn walk(&mut self, node: Node<'_, '_>, parent: &Computed, ctx: BlockCtx) {
        if node.is_text() {
            if let Some(t) = node.text() {
                self.push_text(t, parent, ctx, None);
            }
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
                self.blocks.push(Block {
                    style: ctx.style,
                    content: BlockContent::Rule,
                });
                return;
            }
            "img" | "image" => {
                let src = node
                    .attribute("src")
                    .or_else(|| node.attribute((XLINK_NS, "href")))
                    .or_else(|| node.attribute("href"));
                if let Some(src) = src {
                    self.flush(0.0);
                    let alt = node.attribute("alt").unwrap_or_default().to_owned();
                    let style = BlockStyle {
                        align: TextAlign::Center,
                        role: BlockRole::Styled,
                        ..ctx.style
                    };
                    self.blocks.push(Block {
                        style,
                        content: BlockContent::Image {
                            path: resolve(&self.base, src),
                            alt,
                        },
                    });
                }
                return;
            }
            _ => {}
        }
        match c.display {
            Display::Block | Display::ListItem => self.walk_block(node, &tag, &c, ctx),
            Display::TableCell => {
                if self.para.as_ref().is_some_and(|p| !p.text.is_empty()) {
                    self.push_raw("  ·  ", &c.text, None);
                }
                self.walk_children(node, &c, ctx);
            }
            Display::Inline | Display::None => {
                let link = (tag == "a")
                    .then(|| node.attribute("href"))
                    .flatten()
                    .map(|h| resolve_link(&self.base, h));
                let noteref = etype.split_whitespace().any(|t| t == "noteref");
                if link.is_some() {
                    for child in node.children() {
                        self.walk_linked(child, &c, ctx, link.as_deref(), noteref);
                    }
                } else {
                    self.walk_children(node, &c, ctx);
                }
            }
        }
    }

    fn walk_children(&mut self, node: Node<'_, '_>, c: &Computed, ctx: BlockCtx) {
        for child in node.children() {
            self.walk(child, c, ctx);
        }
    }

    fn walk_linked(
        &mut self,
        node: Node<'_, '_>,
        parent: &Computed,
        ctx: BlockCtx,
        link: Option<&str>,
        noteref: bool,
    ) {
        if node.is_text() {
            if let Some(t) = node.text() {
                let start = self.para.as_ref().map_or(0, |p| p.spans.len());
                self.push_text(t, parent, ctx, link);
                if let Some(p) = &mut self.para {
                    let from = start.min(p.spans.len());
                    for s in &mut p.spans[from..] {
                        s.noteref |= noteref;
                    }
                }
            }
        } else if node.is_element() {
            let c = self.styler.compute(node, parent);
            if c.display == Display::None || c.out_of_flow {
                return;
            }
            for child in node.children() {
                self.walk_linked(child, &c, ctx, link, noteref);
            }
        }
    }

    fn walk_block(&mut self, node: Node<'_, '_>, tag: &str, c: &Computed, ctx: BlockCtx) {
        self.flush(0.0);
        self.pending_top = self.pending_top.max(c.margin[0]);
        self.pending_break |= c.break_before;
        let role = role_of(tag, c);
        let left = ctx.left + c.margin[3];
        let right = ctx.right + c.margin[1];
        let mut style = block_style(c, role);
        style.margin_left_em = left;
        style.margin_right_em = right;
        let inner = BlockCtx { style, left, right };
        if c.display == Display::ListItem {
            let marker = list_marker(node);
            self.ensure_para(inner);
            self.push_raw(&marker, &c.text, None);
        }
        self.walk_children(node, c, inner);
        self.flush(c.margin[2]);
    }

    fn collect_note(&mut self, node: Node<'_, '_>, parent: &Computed) {
        let mut sub = Builder::new(self.styler, &self.base);
        let c = self.styler.compute(node, parent);
        let ctx = BlockCtx {
            style: block_style(&c, BlockRole::Styled),
            left: 0.0,
            right: 0.0,
        };
        sub.walk_children(node, &c, ctx);
        sub.flush(0.0);
        if let Some(id) = node.attribute("id") {
            self.notes.insert(id.to_owned(), sub.blocks);
        }
    }

    fn push_break(&mut self, c: &Computed, ctx: BlockCtx) {
        self.ensure_para(ctx);
        if let Some(p) = &mut self.para
            && !p.text.is_empty()
        {
            if p.text.ends_with(' ') {
                p.text.pop();
                if let Some(last) = p.spans.last_mut() {
                    last.range.end = p.text.len();
                }
            }
            self.push_raw("\n", &c.text, None);
        }
    }

    fn ensure_para(&mut self, ctx: BlockCtx) {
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
            });
        }
    }

    fn push_text(&mut self, raw: &str, c: &Computed, ctx: BlockCtx, link: Option<&str>) {
        if c.hidden {
            return;
        }
        let text = if c.white_space == WhiteSpace::Pre {
            raw.to_owned()
        } else {
            collapse(raw)
        };
        let text = transform(&text, c.transform);
        let at_start = self
            .para
            .as_ref()
            .is_none_or(|p| p.text.is_empty() || p.text.ends_with([' ', '\n']));
        let block_start = self.para.as_ref().is_none_or(|p| p.text.is_empty());
        let text = if c.white_space != WhiteSpace::Pre && at_start {
            text.trim_start().to_owned()
        } else if block_start {
            // As in HTML, a newline straight after <pre> isn't content.
            text.strip_prefix('\n').map_or(text.clone(), str::to_owned)
        } else {
            text
        };
        if text.is_empty() {
            return;
        }
        self.ensure_para(ctx);
        self.push_raw(&text, &c.text, link);
    }

    fn push_raw(&mut self, text: &str, style: &InlineStyle, link: Option<&str>) {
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

    fn flush(&mut self, margin_bottom: f32) {
        if let Some(mut p) = self.para.take() {
            let trimmed = p.text.trim_end_matches([' ', '\n']).len();
            p.text.truncate(trimmed);
            p.spans.retain_mut(|s| {
                s.range.end = s.range.end.min(trimmed);
                s.range.start < s.range.end
            });
            if !p.text.is_empty() {
                p.style.margin_bottom_em = p.style.margin_bottom_em.max(margin_bottom);
                self.blocks.push(Block {
                    style: p.style,
                    content: BlockContent::Text {
                        text: p.text,
                        spans: p.spans,
                    },
                });
                return;
            }
            self.pending_top = self.pending_top.max(p.style.margin_top_em);
        }
        if let Some(last) = self.blocks.last_mut() {
            last.style.margin_bottom_em = last.style.margin_bottom_em.max(margin_bottom);
        }
    }
}

fn block_style(c: &Computed, role: BlockRole) -> BlockStyle {
    BlockStyle {
        role,
        align: c.align.unwrap_or_default(),
        indent_em: c.indent_em,
        margin_top_em: 0.0,
        margin_bottom_em: 0.0,
        margin_left_em: c.margin[3],
        margin_right_em: c.margin[1],
        break_before: false,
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

fn collapse(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut space = false;
    for ch in s.chars() {
        if ch.is_whitespace() && ch != '\u{a0}' {
            space = true;
        } else {
            if space {
                out.push(' ');
                space = false;
            }
            out.push(ch);
        }
    }
    if space {
        out.push(' ');
    }
    out
}

fn transform(s: &str, t: Transform) -> String {
    match t {
        Transform::None => s.to_owned(),
        Transform::Upper => s.to_uppercase(),
        Transform::Lower => s.to_lowercase(),
        Transform::Capitalize => {
            let mut out = String::with_capacity(s.len());
            let mut prev_space = true;
            for ch in s.chars() {
                if prev_space {
                    out.extend(ch.to_uppercase());
                } else {
                    out.push(ch);
                }
                prev_space = ch.is_whitespace();
            }
            out
        }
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

trait LocalName {
    fn has_tag_name_local(&self, name: &str) -> bool;
}

impl LocalName for Node<'_, '_> {
    fn has_tag_name_local(&self, name: &str) -> bool {
        self.is_element() && self.tag_name().name().eq_ignore_ascii_case(name)
    }
}
