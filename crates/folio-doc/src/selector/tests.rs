use super::Selector;

const DOC: &str = r#"<html xmlns:epub="http://www.idpf.org/2007/ops"><body>
<section id="s" epub:type="chapter"><h2 class="t big">T</h2><p id="a">A</p><p id="b" class="x">B</p><div><p id="c">C</p></div><p id="d">D</p></section>
</body></html>"#;

fn ids(sel: &str) -> Vec<String> {
    let doc = roxmltree::Document::parse(DOC).unwrap();
    let s = Selector::parse(sel).unwrap_or_else(|| panic!("{sel} did not parse"));
    doc.descendants()
        .filter(|n| s.matches(*n))
        .filter_map(|n| n.attribute("id"))
        .map(str::to_owned)
        .collect()
}

#[test]
fn combinators() {
    assert_eq!(ids("section p"), ["a", "b", "c", "d"]);
    assert_eq!(ids("section > p"), ["a", "b", "d"]);
    assert_eq!(ids("h2 + p"), ["a"]);
    assert_eq!(ids("h2 ~ p"), ["a", "b", "d"]);
    assert_eq!(ids("p + p"), ["b"]);
}

#[test]
fn simple_selectors_and_pseudos() {
    assert_eq!(ids("p.x"), ["b"]);
    assert_eq!(ids("#c"), ["c"]);
    assert_eq!(ids("[epub|type~=\"chapter\"]"), ["s"]);
    assert_eq!(ids("section > p:first-of-type"), ["a"]);
    assert_eq!(ids("section > p:last-child"), ["d"]);
    assert_eq!(ids("section > p:not(.x)"), ["a", "d"]);
    assert_eq!(ids("section > *:nth-child(2n+1)"), ["b", "d"]);
}

#[test]
fn unsupported_selectors_are_rejected() {
    assert!(Selector::parse("p::first-line").is_none());
    assert!(Selector::parse("a:hover").is_none());
}

#[test]
fn specificity_orders_id_class_tag() {
    let s = |x| Selector::parse(x).unwrap().specificity;
    assert!(s("#a") > s(".x.y"));
    assert!(s(".x") > s("section p"));
    assert_eq!(s("h2.t.big"), 201);
}
