//! Resolving manifest hrefs, which are relative to the package document, into container paths.

/// Joins `href` onto the directory of `base` and normalises `.` and `..` segments.
/// Percent-encoded characters are decoded, since zip entries store the plain names.
pub fn resolve(base: &str, href: &str) -> String {
    let href = href.split('#').next().unwrap_or_default();
    let dir = base.rsplit_once('/').map_or("", |(dir, _)| dir);
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    for segment in href.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    percent_decode(&parts.join("/"))
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(hex) = s.get(i + 1..i + 3)
            && let Ok(b) = u8::from_str_radix(hex, 16)
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_owned())
}

#[cfg(test)]
mod tests {
    use super::resolve;

    #[test]
    fn hrefs_resolve_against_the_opf_directory() {
        assert_eq!(
            resolve("OEBPS/content.opf", "text/ch1.xhtml"),
            "OEBPS/text/ch1.xhtml"
        );
        assert_eq!(resolve("content.opf", "ch1.xhtml"), "ch1.xhtml");
        assert_eq!(
            resolve("OEBPS/content.opf", "../images/a.png"),
            "images/a.png"
        );
        assert_eq!(
            resolve("OEBPS/content.opf", "./ch1.xhtml#note"),
            "OEBPS/ch1.xhtml"
        );
        assert_eq!(
            resolve("OEBPS/content.opf", "My%20Chapter.xhtml"),
            "OEBPS/My Chapter.xhtml"
        );
    }
}
