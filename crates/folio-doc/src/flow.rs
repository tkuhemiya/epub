//! Text as it flows onto the page: whitespace collapsed and case transformed as CSS asks, with
//! marks back to where each part sits in the source (DoD H2).

use roxmltree::Node;

use crate::style::{Transform, WhiteSpace};

/// Text ready for a block, and its `(byte, UTF-16 offset in the source node)` marks.
pub struct Flowed {
    pub text: String,
    pub marks: Vec<(usize, usize)>,
}

/// Where a paragraph stands when more text arrives.
#[derive(Clone, Copy)]
pub struct Place {
    /// At the start of a line, where collapsed text drops its leading space.
    pub line_start: bool,
    pub block_start: bool,
}

/// Flows `raw`. `offset` is how far into its CFI text node it starts.
pub fn flow(raw: &str, ws: WhiteSpace, case: Transform, at: Place, offset: usize) -> Flowed {
    let mut out = Flowed {
        text: String::with_capacity(raw.len()),
        marks: Vec::new(),
    };
    // Where the next output byte would come from if nothing had been dropped.
    let mut expected = None;
    let mut source = offset;
    let mut pending: Option<usize> = None;
    let mut after_space = true;
    let mut emit = |out: &mut Flowed, ch: char, from: usize| {
        if expected != Some(from) {
            out.marks.push((out.text.len(), from));
        }
        let before = out.text.len();
        match case {
            Transform::Upper => out.text.extend(ch.to_uppercase()),
            Transform::Lower => out.text.extend(ch.to_lowercase()),
            Transform::Capitalize if after_space => out.text.extend(ch.to_uppercase()),
            Transform::None | Transform::Capitalize => out.text.push(ch),
        }
        after_space = ch.is_whitespace();
        let added: usize = out.text[before..].chars().map(char::len_utf16).sum();
        // A character that changed length in the transform breaks the run.
        expected = (added == ch.len_utf16()).then_some(from + added);
    };
    let pre = ws == WhiteSpace::Pre;
    for (i, ch) in raw.chars().enumerate() {
        let from = source;
        source += ch.len_utf16();
        if pre {
            // As in HTML, a newline straight after <pre> isn't content.
            if !(i == 0 && ch == '\n' && at.block_start) {
                emit(&mut out, ch, from);
            }
        } else if ch.is_whitespace() && ch != '\u{a0}' {
            pending = pending.or(Some(from));
        } else {
            if let Some(space) = pending.take()
                && !(at.line_start && out.text.is_empty())
            {
                emit(&mut out, ' ', space);
            }
            emit(&mut out, ch, from);
        }
    }
    if let Some(space) = pending
        && !(at.line_start && out.text.is_empty())
    {
        emit(&mut out, ' ', space);
    }
    out
}

/// A node's CFI steps from the root element, and how far into the last step it starts: elements
/// are even, the text between them odd, and text split by a comment is one node.
pub fn cfi_path(node: Node<'_, '_>) -> (String, usize) {
    let mut steps = Vec::new();
    let mut offset = 0;
    let mut at = node;
    if node.is_text() {
        let mut elements = 0;
        let mut same = true;
        let mut prev = node.prev_sibling();
        while let Some(p) = prev {
            if p.is_element() {
                elements += 1;
                same = false;
            } else if p.is_text() && same {
                offset += p.text().unwrap_or_default().encode_utf16().count();
            }
            prev = p.prev_sibling();
        }
        steps.push(2 * elements + 1);
        let Some(parent) = node.parent() else {
            return (String::new(), 0);
        };
        at = parent;
    }
    while let Some(parent) = at.parent().filter(Node::is_element) {
        let before = std::iter::successors(at.prev_sibling_element(), Node::prev_sibling_element);
        steps.push(2 * (before.count() + 1));
        at = parent;
    }
    let path = steps.iter().rev().fold(String::new(), |mut s, n| {
        s.push('/');
        s.push_str(&n.to_string());
        s
    });
    (path, offset)
}

#[cfg(test)]
mod tests {
    use super::{Place, flow};
    use crate::style::{Transform, WhiteSpace};

    const MID: Place = Place {
        line_start: false,
        block_start: false,
    };

    #[test]
    fn collapsed_whitespace_leaves_marks_to_the_source() {
        let f = flow("one\n   two", WhiteSpace::Normal, Transform::None, MID, 10);
        assert_eq!(f.text, "one two");
        assert_eq!(f.marks, [(0, 10), (4, 17)]);
        let start = Place {
            line_start: true,
            block_start: true,
        };
        let f = flow("\n  x ", WhiteSpace::Normal, Transform::Upper, start, 0);
        assert_eq!((f.text.as_str(), f.marks), ("X ", vec![(0, 3)]));
        let f = flow("\n a", WhiteSpace::Pre, Transform::None, start, 0);
        assert_eq!(f.text, " a");
    }

    #[test]
    fn capitals_start_each_word() {
        let f = flow(
            "war and peace",
            WhiteSpace::Normal,
            Transform::Capitalize,
            MID,
            0,
        );
        assert_eq!(f.text, "War And Peace");
        assert_eq!(f.marks.len(), 1);
    }
}
