//! Placeholders declared on an HTML `<layout>` (`placeholder="title"` and so on).
//!
//! The shape writers write a placeholder's text with explicit run and paragraph properties, as
//! they do on a slide. On a layout those properties must instead be the placeholder's list
//! style: slides inherit `<a:lstStyle>`, not the formatting of the prompt text. [`hoist`]
//! moves the properties of each level's first paragraph into `<a:lvlNpPr>` and leaves the
//! prompt paragraphs with only their level and language.

use roxmltree::{Document, Node};

const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const NS_P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";

/// Run attributes that describe the text itself rather than its formatting.
const RUN_ONLY_ATTRS: [&str; 7] = [
    "lang", "altLang", "dirty", "err", "smtClean", "noProof", "bmk",
];

/// Rewrite every placeholder text body of a layout part so its formatting is a list style.
/// Returns the input unchanged when it holds no placeholder or does not parse.
pub(crate) fn hoist(layout_xml: &str) -> String {
    if !layout_xml.contains("<p:ph") {
        return layout_xml.to_string();
    }
    let Ok(doc) = Document::parse(layout_xml) else {
        return layout_xml.to_string();
    };
    let mut edits: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    for sp in doc
        .descendants()
        .filter(|n| is(*n, NS_P, "sp") && has_placeholder(*n))
    {
        if let Some(body) = child(sp, NS_P, "txBody") {
            hoist_body(layout_xml, body, &mut edits);
        }
    }
    edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    let mut out = layout_xml.to_string();
    for (range, text) in edits {
        out.replace_range(range, &text);
    }
    out
}

fn hoist_body(xml: &str, body: Node<'_, '_>, edits: &mut Vec<(std::ops::Range<usize>, String)>) {
    let Some(lst_style) = child(body, NS_A, "lstStyle") else {
        return;
    };
    let mut levels: [Option<String>; 9] = Default::default();
    for para in body.children().filter(|n| is(*n, NS_A, "p")) {
        let p_pr = child(para, NS_A, "pPr");
        let level = p_pr
            .and_then(|p| p.attribute("lvl"))
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0)
            .min(8);
        let r_pr = para
            .children()
            .filter(|n| is(*n, NS_A, "r") || is(*n, NS_A, "fld"))
            .find_map(|run| child(run, NS_A, "rPr"))
            .or_else(|| child(para, NS_A, "endParaRPr"));
        if levels[level].is_none() {
            levels[level] = Some(level_style(xml, level, p_pr, r_pr));
        }
        if let Some(p_pr) = p_pr {
            let lvl = p_pr
                .attribute("lvl")
                .map(|v| format!(r#" lvl="{v}""#))
                .unwrap_or_default();
            edits.push((p_pr.range(), format!("<a:pPr{lvl}/>")));
        }
        for run in para.children().filter(|n| is(*n, NS_A, "r")) {
            let text = child(run, NS_A, "t")
                .and_then(|t| t.text())
                .unwrap_or_default();
            if text.is_empty() {
                // The empty run of an empty placeholder carried only its text style.
                edits.push((run.range(), String::new()));
            } else if let Some(run_pr) = child(run, NS_A, "rPr") {
                edits.push((run_pr.range(), bare_run_props(run_pr)));
            }
        }
        for run_pr in para.descendants().filter(|n| {
            (is(*n, NS_A, "rPr") && n.parent().is_some_and(|p| !is(p, NS_A, "r")))
                || is(*n, NS_A, "endParaRPr")
        }) {
            edits.push((run_pr.range(), bare_run_props(run_pr)));
        }
    }
    let styles: String = levels.into_iter().flatten().collect();
    let lst = if styles.is_empty() {
        "<a:lstStyle/>".to_string()
    } else {
        format!("<a:lstStyle>{styles}</a:lstStyle>")
    };
    edits.push((lst_style.range(), lst));
}

/// `<a:lvlNpPr>` from a paragraph's `<a:pPr>` and the run properties of its first run.
fn level_style(
    xml: &str,
    level: usize,
    p_pr: Option<Node<'_, '_>>,
    r_pr: Option<Node<'_, '_>>,
) -> String {
    let tag = format!("a:lvl{}pPr", level + 1);
    let mut out = format!("<{tag}");
    let mut inner = String::new();
    if let Some(p_pr) = p_pr {
        for attr in p_pr.attributes().filter(|a| a.name() != "lvl") {
            out.push_str(&format!(r#" {}="{}""#, attr.name(), escape(attr.value())));
        }
        for c in p_pr
            .children()
            .filter(|c| c.is_element() && !is(*c, NS_A, "defRPr") && !is(*c, NS_A, "extLst"))
        {
            inner.push_str(&xml[c.range()]);
        }
    }
    if let Some(r_pr) = r_pr {
        let attrs: String = r_pr
            .attributes()
            .filter(|a| !RUN_ONLY_ATTRS.contains(&a.name()))
            .map(|attr| format!(r#" {}="{}""#, attr.name(), escape(attr.value())))
            .collect();
        let children: String = r_pr
            .children()
            .filter(|c| {
                c.is_element()
                    && !is(*c, NS_A, "hlinkClick")
                    && !is(*c, NS_A, "hlinkMouseOver")
                    && !is(*c, NS_A, "extLst")
            })
            .map(|c| &xml[c.range()])
            .collect();
        // A run that sets nothing leaves the level to the master.
        if !children.is_empty() {
            inner.push_str(&format!("<a:defRPr{attrs}>{children}</a:defRPr>"));
        } else if !attrs.is_empty() {
            inner.push_str(&format!("<a:defRPr{attrs}/>"));
        }
    }
    if inner.is_empty() && !out.contains(' ') {
        return String::new();
    }
    if inner.is_empty() {
        out.push_str("/>");
    } else {
        out.push('>');
        out.push_str(&inner);
        out.push_str(&format!("</{tag}>"));
    }
    out
}

/// A run's properties with only the attributes that describe the text, such as its language.
fn bare_run_props(r_pr: Node<'_, '_>) -> String {
    let tag = if is(r_pr, NS_A, "endParaRPr") {
        "a:endParaRPr"
    } else {
        "a:rPr"
    };
    let attrs: String = r_pr
        .attributes()
        .filter(|a| RUN_ONLY_ATTRS.contains(&a.name()))
        .map(|a| format!(r#" {}="{}""#, a.name(), escape(a.value())))
        .collect();
    format!("<{tag}{attrs}/>")
}

fn has_placeholder(sp: Node<'_, '_>) -> bool {
    child(sp, NS_P, "nvSpPr")
        .and_then(|nv| child(nv, NS_P, "nvPr"))
        .and_then(|nv| child(nv, NS_P, "ph"))
        .is_some()
}

fn child<'a, 'i>(node: Node<'a, 'i>, ns: &str, name: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|c| is(*c, ns, name))
}

fn is(node: Node<'_, '_>, ns: &str, name: &str) -> bool {
    node.is_element() && node.tag_name().name() == name && node.tag_name().namespace() == Some(ns)
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::hoist;

    const DOC: &str = concat!(
        r#"<p:sldLayout xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" "#,
        r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree>"#,
        r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="Title"/><p:cNvSpPr/><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr>"#,
        r#"<p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/>"#,
        r#"<a:p><a:pPr algn="l"><a:buNone/></a:pPr><a:r><a:rPr lang="en-GB" sz="2400" b="1">"#,
        r#"<a:solidFill><a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mj-lt"/></a:rPr>"#,
        r#"<a:t>Click to edit title</a:t></a:r></a:p>"#,
        r#"<a:p><a:pPr lvl="1"/><a:r><a:rPr lang="en-GB" sz="1600"/><a:t>Second level</a:t></a:r></a:p>"#,
        r#"</p:txBody></p:sp>"#,
        r#"<p:sp><p:nvSpPr><p:cNvPr id="3" name="Art"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/>"#,
        r#"<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-GB" sz="900"/><a:t>x</a:t></a:r></a:p></p:txBody></p:sp>"#,
        r#"</p:spTree></p:cSld></p:sldLayout>"#,
    );

    #[test]
    fn moves_the_first_paragraph_of_each_level_into_the_list_style() {
        let out = hoist(DOC);
        assert!(out.contains(concat!(
            r#"<a:lstStyle><a:lvl1pPr algn="l"><a:buNone/><a:defRPr sz="2400" b="1">"#,
            r#"<a:solidFill><a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mj-lt"/></a:defRPr></a:lvl1pPr>"#,
            r#"<a:lvl2pPr><a:defRPr sz="1600"/></a:lvl2pPr></a:lstStyle>"#,
        )), "{out}");
        assert!(
            out.contains(
                r#"<a:p><a:pPr/><a:r><a:rPr lang="en-GB"/><a:t>Click to edit title</a:t>"#
            )
        );
        assert!(out.contains(r#"<a:pPr lvl="1"/><a:r><a:rPr lang="en-GB"/><a:t>Second level"#));
        // A shape that is not a placeholder keeps its formatting.
        assert!(out.contains(r#"<a:rPr lang="en-GB" sz="900"/><a:t>x</a:t>"#));
        roxmltree::Document::parse(&out).expect("well-formed");
    }

    #[test]
    fn leaves_a_layout_without_placeholders_alone() {
        let xml = r#"<p:sldLayout xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"/>"#;
        assert_eq!(hoist(xml), xml);
    }
}
