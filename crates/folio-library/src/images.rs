//! Image dimensions from file headers, so pages can reserve space before decoding.

/// Pixel width and height of a PNG, GIF, JPEG or SVG, read from its header.
pub fn image_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        let w = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
        let h = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?);
        return Some((w, h));
    }
    if bytes.starts_with(b"GIF8") {
        let w = u16::from_le_bytes(bytes.get(6..8)?.try_into().ok()?);
        let h = u16::from_le_bytes(bytes.get(8..10)?.try_into().ok()?);
        return Some((u32::from(w), u32::from(h)));
    }
    if bytes.starts_with(&[0xFF, 0xD8]) {
        return jpeg_size(bytes);
    }
    svg_size(bytes)
}

/// An SVG's size: its `width` and `height`, or its view box when those are missing or relative.
fn svg_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let head = String::from_utf8_lossy(bytes.get(..4096).unwrap_or(bytes)).into_owned();
    let tag = head.get(head.find("<svg")?..)?;
    let tag = tag.get(..tag.find('>').unwrap_or(tag.len()))?;
    let length = |name| -> Option<u32> {
        let value = attribute(tag, name)?;
        let number = value.trim_end_matches("px");
        whole(number)
    };
    if let (Some(w), Some(h)) = (length("width"), length("height")) {
        return Some((w, h));
    }
    let view = attribute(tag, "viewBox")?;
    let mut numbers = view.split([' ', ',']).filter(|n| !n.is_empty()).skip(2);
    Some((whole(numbers.next()?)?, whole(numbers.next()?)?))
}

/// A length such as `120` or `120.5`, to the whole pixel. None for zero, or units.
fn whole(number: &str) -> Option<u32> {
    let (int, rest) = number.split_once('.').unwrap_or((number, "0"));
    let n: u32 = int.trim().parse().ok()?;
    (n > 0 && rest.bytes().all(|b| b.is_ascii_digit())).then_some(n)
}

fn attribute<'t>(tag: &'t str, name: &str) -> Option<&'t str> {
    tag.match_indices(name).find_map(|(i, _)| {
        let starts = tag[..i].ends_with(char::is_whitespace);
        let rest = tag[i + name.len()..].trim_start().strip_prefix('=')?;
        let rest = rest.trim_start();
        let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let value = rest[1..].split(quote).next()?;
        starts.then_some(value.trim())
    })
}

fn jpeg_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let mut i = 2;
    while i + 9 < bytes.len() {
        if bytes[i] != 0xFF {
            i += 1;
            continue;
        }
        let marker = bytes[i + 1];
        let len = usize::from(u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]));
        // Start-of-frame markers carry the size; DHT (C4), JPG (C8) and DAC (CC) don't.
        if (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            let h = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]);
            let w = u16::from_be_bytes([bytes[i + 7], bytes[i + 8]]);
            return Some((u32::from(w), u32::from(h)));
        }
        if marker == 0xD8 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            i += 2;
        } else {
            i += 2 + len;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::image_size;

    // DoD L1: SVG pictures reserve their space like any other.
    #[test]
    fn svg_sizes_come_from_attributes_or_the_view_box() {
        let size = |tag: &str| image_size(format!("<?xml version='1.0'?>\n{tag}").as_bytes());
        assert_eq!(
            size(r#"<svg width="120" height="80.5px">"#),
            Some((120, 80))
        );
        assert_eq!(
            size(r#"<svg width="100%" height="100%" viewBox="0 0 600 800">"#),
            Some((600, 800))
        );
        assert_eq!(size("<svg stroke-width='3'>"), None);
        assert_eq!(size("<html/>"), None);
    }
}
