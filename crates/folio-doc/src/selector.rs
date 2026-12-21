//! CSS selectors: the subset EPUB stylesheets use, matched against roxmltree elements.

use roxmltree::Node;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Combinator {
    Descendant,
    Child,
    Adjacent,
    Sibling,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum AttrOp {
    Exists,
    Eq(String),
    Includes(String),
    Prefix(String),
    Suffix(String),
    Substr(String),
    Dash(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Pseudo {
    FirstChild,
    LastChild,
    OnlyChild,
    FirstOfType,
    LastOfType,
    Root,
    NthChild(i32, i32),
    Not(Box<Compound>),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Compound {
    tag: Option<String>,
    ids: Vec<String>,
    classes: Vec<String>,
    attrs: Vec<(String, AttrOp)>,
    pseudos: Vec<Pseudo>,
}

/// A parsed complex selector, stored right-to-left for matching.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selector {
    /// `(compound, combinator to its left)`, rightmost first.
    parts: Vec<(Compound, Option<Combinator>)>,
    pub specificity: u32,
}

impl Selector {
    /// Parses one selector. Returns None for anything unsupported (pseudo-elements,
    /// dynamic pseudo-classes), so the rule is skipped rather than misapplied.
    pub fn parse(src: &str) -> Option<Self> {
        let mut p = Parser {
            s: src.as_bytes(),
            i: 0,
        };
        let mut seq: Vec<(Option<Combinator>, Compound)> = Vec::new();
        let mut comb = None;
        loop {
            let had_ws = p.ws();
            if p.done() {
                break;
            }
            let c = p.peek();
            if matches!(c, b'>' | b'+' | b'~') {
                p.i += 1;
                comb = Some(match c {
                    b'>' => Combinator::Child,
                    b'+' => Combinator::Adjacent,
                    _ => Combinator::Sibling,
                });
                continue;
            }
            if had_ws && !seq.is_empty() && comb.is_none() {
                comb = Some(Combinator::Descendant);
            }
            let compound = p.compound()?;
            seq.push((
                if seq.is_empty() {
                    None
                } else {
                    comb.take().or(Some(Combinator::Descendant))
                },
                compound,
            ));
        }
        if seq.is_empty() {
            return None;
        }
        let specificity = seq.iter().map(|(_, c)| c.specificity()).sum();
        let parts = seq.into_iter().rev().map(|(comb, c)| (c, comb)).collect();
        Some(Self { parts, specificity })
    }

    pub fn matches(&self, node: Node<'_, '_>) -> bool {
        match_from(&self.parts, 0, node)
    }
}

fn match_from(parts: &[(Compound, Option<Combinator>)], k: usize, node: Node<'_, '_>) -> bool {
    let Some((compound, comb)) = parts.get(k) else {
        return true;
    };
    if !compound.matches(node) {
        return false;
    }
    match comb {
        None => true,
        Some(Combinator::Child) => node
            .parent_element()
            .is_some_and(|p| match_from(parts, k + 1, p)),
        Some(Combinator::Descendant) => node
            .ancestors()
            .skip(1)
            .filter(Node::is_element)
            .any(|a| match_from(parts, k + 1, a)),
        Some(Combinator::Adjacent) => node
            .prev_sibling_element()
            .is_some_and(|s| match_from(parts, k + 1, s)),
        Some(Combinator::Sibling) => {
            let mut s = node.prev_sibling_element();
            while let Some(sib) = s {
                if match_from(parts, k + 1, sib) {
                    return true;
                }
                s = sib.prev_sibling_element();
            }
            false
        }
    }
}

impl Compound {
    fn specificity(&self) -> u32 {
        let ids = u32::try_from(self.ids.len()).unwrap_or(99).min(99);
        let mut classes = u32::try_from(self.classes.len() + self.attrs.len())
            .unwrap_or(99)
            .min(99);
        let mut tags = u32::from(self.tag.is_some());
        for p in &self.pseudos {
            if let Pseudo::Not(inner) = p {
                let s = inner.specificity();
                classes += s / 100 % 100;
                tags += s % 100;
            } else {
                classes += 1;
            }
        }
        ids * 10_000 + classes * 100 + tags
    }

    fn matches(&self, node: Node<'_, '_>) -> bool {
        if !node.is_element() {
            return false;
        }
        if let Some(tag) = &self.tag
            && !node.tag_name().name().eq_ignore_ascii_case(tag)
        {
            return false;
        }
        let id = node.attribute("id").unwrap_or_default();
        if self.ids.iter().any(|i| i != id) {
            return false;
        }
        if !self.classes.is_empty() {
            let class = node.attribute("class").unwrap_or_default();
            if !self
                .classes
                .iter()
                .all(|c| class.split_whitespace().any(|x| x == c))
            {
                return false;
            }
        }
        self.attrs
            .iter()
            .all(|(name, op)| attr_matches(node, name, op))
            && self.pseudos.iter().all(|p| pseudo_matches(node, p))
    }
}

fn attr_value<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attributes()
        .find(|a| a.name().eq_ignore_ascii_case(name))
        .map(|a| a.value())
}

fn attr_matches(node: Node<'_, '_>, name: &str, op: &AttrOp) -> bool {
    let Some(v) = attr_value(node, name) else {
        return false;
    };
    match op {
        AttrOp::Exists => true,
        AttrOp::Eq(x) => v == x,
        AttrOp::Includes(x) => v.split_whitespace().any(|w| w == x),
        AttrOp::Prefix(x) => v.starts_with(x.as_str()),
        AttrOp::Suffix(x) => v.ends_with(x.as_str()),
        AttrOp::Substr(x) => v.contains(x.as_str()),
        AttrOp::Dash(x) => v == x || v.starts_with(&format!("{x}-")),
    }
}

fn siblings_of<'a, 'i>(node: Node<'a, 'i>) -> impl Iterator<Item = Node<'a, 'i>> {
    node.parent()
        .into_iter()
        .flat_map(|p| p.children().filter(Node::is_element))
}

fn pseudo_matches(node: Node<'_, '_>, p: &Pseudo) -> bool {
    let name = node.tag_name().name();
    match p {
        Pseudo::FirstChild => node.prev_sibling_element().is_none(),
        Pseudo::LastChild => node.next_sibling_element().is_none(),
        Pseudo::OnlyChild => {
            node.prev_sibling_element().is_none() && node.next_sibling_element().is_none()
        }
        Pseudo::FirstOfType => {
            siblings_of(node).find(|s| s.tag_name().name() == name) == Some(node)
        }
        Pseudo::LastOfType => {
            siblings_of(node)
                .filter(|s| s.tag_name().name() == name)
                .last()
                == Some(node)
        }
        Pseudo::Root => node.parent_element().is_none(),
        Pseudo::NthChild(a, b) => {
            let index = i32::try_from(siblings_of(node).position(|s| s == node).unwrap_or(0) + 1)
                .unwrap_or(i32::MAX);
            if *a == 0 {
                index == *b
            } else {
                (index - b) % a == 0 && (index - b) / a >= 0
            }
        }
        Pseudo::Not(inner) => !inner.matches(node),
    }
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn done(&self) -> bool {
        self.i >= self.s.len()
    }
    fn peek(&self) -> u8 {
        self.s.get(self.i).copied().unwrap_or(0)
    }
    fn ws(&mut self) -> bool {
        let start = self.i;
        while !self.done() && self.peek().is_ascii_whitespace() {
            self.i += 1;
        }
        self.i > start
    }
    fn ident(&mut self) -> String {
        let start = self.i;
        while !self.done()
            && (self.peek().is_ascii_alphanumeric()
                || matches!(self.peek(), b'-' | b'_' | b'\\')
                || self.peek() >= 0x80)
        {
            self.i += 1;
        }
        String::from_utf8_lossy(&self.s[start..self.i]).replace('\\', "")
    }

    fn compound(&mut self) -> Option<Compound> {
        let mut c = Compound::default();
        let start = self.i;
        if self.peek() == b'*' {
            self.i += 1;
        } else if self.peek().is_ascii_alphabetic() {
            let mut tag = self.ident();
            if self.peek() == b'|' {
                self.i += 1;
                tag = self.ident();
            }
            c.tag = Some(tag.to_ascii_lowercase());
        }
        loop {
            match self.peek() {
                b'.' => {
                    self.i += 1;
                    c.classes.push(self.ident());
                }
                b'#' => {
                    self.i += 1;
                    c.ids.push(self.ident());
                }
                b'[' => c.attrs.push(self.attr()?),
                b':' => {
                    self.i += 1;
                    if self.peek() == b':' {
                        return None;
                    }
                    c.pseudos.push(self.pseudo()?);
                }
                _ => break,
            }
        }
        (self.i > start).then_some(c)
    }

    fn attr(&mut self) -> Option<(String, AttrOp)> {
        let end = self.s[self.i..].iter().position(|&b| b == b']')? + self.i;
        let inner = std::str::from_utf8(&self.s[self.i + 1..end]).ok()?;
        self.i = end + 1;
        let ops = ["~=", "^=", "$=", "*=", "|=", "="];
        let found = ops
            .iter()
            .filter_map(|op| inner.find(op).map(|k| (k, *op)))
            .min_by_key(|(k, _)| *k);
        let (name, op) = match found {
            None => (inner, AttrOp::Exists),
            Some((k, op)) => {
                let raw = inner[k + op.len()..].trim();
                let raw = raw.strip_suffix(" i").unwrap_or(raw).trim();
                let v = raw.trim_matches(|c| c == '"' || c == '\'').to_owned();
                let op = match op {
                    "~=" => AttrOp::Includes(v),
                    "^=" => AttrOp::Prefix(v),
                    "$=" => AttrOp::Suffix(v),
                    "*=" => AttrOp::Substr(v),
                    "|=" => AttrOp::Dash(v),
                    _ => AttrOp::Eq(v),
                };
                (&inner[..k], op)
            }
        };
        let name = name.trim();
        let name = name.rsplit('|').next().unwrap_or(name).to_ascii_lowercase();
        Some((name, op))
    }

    fn pseudo(&mut self) -> Option<Pseudo> {
        let name = self.ident().to_ascii_lowercase();
        let arg = if self.peek() == b'(' {
            let end = self.s[self.i..].iter().position(|&b| b == b')')? + self.i;
            let a = String::from_utf8_lossy(&self.s[self.i + 1..end])
                .trim()
                .to_owned();
            self.i = end + 1;
            Some(a)
        } else {
            None
        };
        Some(match (name.as_str(), arg) {
            ("first-child", None) => Pseudo::FirstChild,
            ("last-child", None) => Pseudo::LastChild,
            ("only-child", None) => Pseudo::OnlyChild,
            ("first-of-type", None) => Pseudo::FirstOfType,
            ("last-of-type", None) => Pseudo::LastOfType,
            ("root", None) => Pseudo::Root,
            ("nth-child", Some(a)) => {
                let (x, y) = parse_nth(&a)?;
                Pseudo::NthChild(x, y)
            }
            ("not", Some(a)) => {
                let mut inner = Parser {
                    s: a.as_bytes(),
                    i: 0,
                };
                Pseudo::Not(Box::new(inner.compound()?))
            }
            _ => return None,
        })
    }
}

fn parse_nth(s: &str) -> Option<(i32, i32)> {
    let s: String = s
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_ascii_lowercase();
    match s.as_str() {
        "odd" => return Some((2, 1)),
        "even" => return Some((2, 0)),
        _ => {}
    }
    match s.split_once('n') {
        None => Some((0, s.parse().ok()?)),
        Some((a, b)) => {
            let a = match a {
                "" | "+" => 1,
                "-" => -1,
                x => x.parse().ok()?,
            };
            let b = if b.is_empty() { 0 } else { b.parse().ok()? };
            Some((a, b))
        }
    }
}

#[cfg(test)]
mod tests;
