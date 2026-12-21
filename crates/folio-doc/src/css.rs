//! A small CSS parser for the subset EPUBs use (DoD L2): rules with selector lists and
//! declarations. At-rules (@media, @font-face, @page, @supports) are skipped for now.

use crate::selector::Selector;

#[derive(Debug, Clone, PartialEq)]
pub struct Decl {
    pub name: String,
    pub value: String,
    pub important: bool,
}

#[derive(Debug, Clone)]
pub struct Rule {
    pub selectors: Vec<Selector>,
    pub decls: Vec<Decl>,
}

#[derive(Debug, Clone, Default)]
pub struct Stylesheet {
    pub rules: Vec<Rule>,
}

impl Stylesheet {
    /// Parses a stylesheet. Never fails: anything unreadable is skipped, like a browser would.
    pub fn parse(src: &str) -> Self {
        let src = strip_comments(src);
        let bytes = src.as_bytes();
        let mut rules = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            i = skip_ws(bytes, i);
            if i >= bytes.len() {
                break;
            }
            if bytes[i] == b'@' {
                i = skip_at_rule(bytes, i);
                continue;
            }
            let Some(open) = find(bytes, i, b'{') else {
                break;
            };
            let close = matching_brace(bytes, open);
            let prelude = &src[i..open];
            let body = &src[open + 1..close.min(src.len())];
            let selectors: Vec<Selector> = split_top(prelude, b',')
                .iter()
                .filter_map(|s| Selector::parse(s.trim()))
                .collect();
            if !selectors.is_empty() {
                rules.push(Rule {
                    selectors,
                    decls: parse_declarations(body),
                });
            }
            i = close + 1;
        }
        Self { rules }
    }
}

/// Parses `name: value; ...` (a rule body or a style attribute).
pub fn parse_declarations(body: &str) -> Vec<Decl> {
    split_top(body, b';')
        .iter()
        .filter_map(|d| {
            let (name, value) = d.split_once(':')?;
            let name = name.trim().to_ascii_lowercase();
            if name.is_empty() {
                return None;
            }
            let mut value = value.trim().to_owned();
            let lower = value.to_ascii_lowercase();
            let important = lower.ends_with("!important");
            if important {
                value.truncate(value.len() - "!important".len());
                let end = value.trim_end().len();
                value.truncate(end);
            }
            Some(Decl {
                name,
                value,
                important,
            })
        })
        .collect()
}

fn strip_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut rest = src;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        match rest[start + 2..].find("*/") {
            Some(end) => rest = &rest[start + 2 + end + 2..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

fn skip_ws(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b';') {
        i += 1;
    }
    i
}

fn find(b: &[u8], from: usize, ch: u8) -> Option<usize> {
    let mut quote = None;
    for (k, &c) in b.iter().enumerate().skip(from) {
        match quote {
            Some(q) if c == q => quote = None,
            None if c == b'"' || c == b'\'' => quote = Some(c),
            None if c == ch => return Some(k),
            Some(_) | None => {}
        }
    }
    None
}

fn matching_brace(b: &[u8], open: usize) -> usize {
    let mut depth = 0usize;
    let mut quote = None;
    for (k, &c) in b.iter().enumerate().skip(open) {
        match quote {
            Some(q) if c == q => quote = None,
            None if c == b'"' || c == b'\'' => quote = Some(c),
            None if c == b'{' => depth += 1,
            None if c == b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return k;
                }
            }
            Some(_) | None => {}
        }
    }
    b.len()
}

/// Skips an at-rule: up to its `;`, or past its balanced `{...}` block.
fn skip_at_rule(b: &[u8], i: usize) -> usize {
    let semi = find(b, i, b';');
    let open = find(b, i, b'{');
    match (semi, open) {
        (Some(s), Some(o)) if s < o => s + 1,
        (_, Some(o)) => matching_brace(b, o) + 1,
        (Some(s), None) => s + 1,
        (None, None) => b.len(),
    }
}

/// Splits on `sep` outside quotes, parentheses and brackets.
pub fn split_top(s: &str, sep: u8) -> Vec<&str> {
    let b = s.as_bytes();
    let mut parts = Vec::new();
    let (mut depth, mut start, mut quote) = (0i32, 0usize, None);
    for (k, &c) in b.iter().enumerate() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None => match c {
                b'"' | b'\'' => quote = Some(c),
                b'(' | b'[' => depth += 1,
                b')' | b']' => depth -= 1,
                _ if c == sep && depth == 0 => {
                    parts.push(&s[start..k]);
                    start = k + 1;
                }
                _ => {}
            },
        }
    }
    parts.push(&s[start..]);
    parts.into_iter().filter(|p| !p.trim().is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::{Stylesheet, parse_declarations};

    #[test]
    fn parses_rules_and_skips_at_rules_and_comments() {
        let css = "/* c */ @charset \"utf-8\"; @media print { p { color: red } }
            p, .x { margin-top: 1em; text-indent: 0 !important }
            @font-face { font-family: X; src: url(a.ttf) }
            h1::before { content: \"x\" } h2 { font-size: 1.5em }";
        let sheet = Stylesheet::parse(css);
        assert_eq!(sheet.rules.len(), 2, "pseudo-element rule dropped");
        assert_eq!(sheet.rules[0].selectors.len(), 2);
        assert!(sheet.rules[0].decls[1].important);
        assert_eq!(sheet.rules[0].decls[1].value, "0");
        assert_eq!(sheet.rules[1].decls[0].name, "font-size");
    }

    #[test]
    fn style_attributes_parse_and_ignore_junk() {
        let d = parse_declarations("font-style: italic;; bogus; MARGIN : 0 auto");
        assert_eq!(d.len(), 2);
        assert_eq!(d[1].name, "margin");
        assert_eq!(d[1].value, "0 auto");
    }
}
