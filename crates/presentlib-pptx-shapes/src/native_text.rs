use presentlib_ir::native_text::{column_count, numbering_scheme, points, tab_stops, writing_mode};
use presentlib_ir::units::pt_to_emu;
use presentlib_layout::LayoutNode;
use presentlib_xml::El;

pub(crate) fn length(ln: &LayoutNode, name: &str, min: f32, max: f32) -> Option<i64> {
    points(ln.node.attrs.get(name)?, min, max).map(pt_to_emu)
}

pub(crate) fn apply_body(pr: El, ln: &LayoutNode) -> El {
    let writing = ln
        .node
        .attrs
        .get("text-writing")
        .and_then(|v| writing_mode(v));
    let columns = ln
        .node
        .attrs
        .get("text-columns")
        .and_then(|v| column_count(v));
    let pr = pr
        .attr_opt("vert", writing)
        .attr_opt("numCol", columns)
        .attr_opt("spcCol", length(ln, "text-column-gap", 0.0, 1000.0));
    let Some(preset) = ln.style.text_warp.as_deref() else {
        return pr;
    };
    if !matches!(
        presentlib_ir::native_text::warp_html_name(preset),
        Some("arch-up" | "arch-down")
    ) {
        return pr;
    }
    let mut warp = El::new("a:prstTxWarp").attr("prst", preset);
    if !ln.style.text_warp_adjustments.is_empty() {
        warp = warp.child(
            El::new("a:avLst").children(ln.style.text_warp_adjustments.iter().map(
                |(key, value)| {
                    El::new("a:gd")
                        .attr("name", key)
                        .attr("fmla", format!("val {value}"))
                },
            )),
        );
    }
    pr.first_child(warp)
}

pub(crate) fn apply_indent(pr: El, ln: &LayoutNode, default: Option<(i64, i64)>) -> El {
    pr.attr_opt(
        "marL",
        length(ln, "paragraph-margin", 0.0, 1000.0).or(default.map(|v| v.0)),
    )
    .attr_opt(
        "indent",
        length(ln, "first-line-indent", -1000.0, 1000.0)
            .or_else(|| length(ln, "hanging-indent", 0.0, 1000.0).map(i64::saturating_neg))
            .or(default.map(|v| v.1)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use presentlib_ir::{Node, NodeKind, RichSpan, Theme};
    use presentlib_layout::{LayoutNode, Rect};
    use presentlib_style::ComputedStyle;

    #[test]
    fn first_line_indent_is_written_as_editable_drawingml_paragraph_indent() {
        let mut node = Node::new(
            "p",
            NodeKind::Text {
                paragraphs: vec![vec![RichSpan::plain("Accessible paragraph.")]],
                text_style: None,
                wrap: true,
                autofit: false,
            },
        );
        node.attrs.insert("first-line-indent".into(), "-8pt".into());
        let layout = LayoutNode::leaf(
            Rect::default(),
            node,
            ComputedStyle::root_default(&Theme::default_theme()),
            14.0,
        );

        let xml = apply_indent(El::new("a:pPr"), &layout, None).to_xml();
        assert!(xml.contains("indent=\"-101600\""), "{xml}");
    }
}

pub(crate) fn tabs(ln: &LayoutNode) -> Option<El> {
    let stops = tab_stops(ln.node.attrs.get("tab-stops")?)?;
    Some(
        El::new("a:tabLst").children(stops.into_iter().map(|(pos, align)| {
            El::new("a:tab")
                .attr("pos", pt_to_emu(pos))
                .attr("algn", align)
        })),
    )
}

pub(crate) fn bullet(ln: &LayoutNode, default: Option<El>, first: bool) -> Option<El> {
    let attrs = &ln.node.attrs;
    if let Some(scheme) = attrs
        .get("numbering")
        .and_then(|value| numbering_scheme(value))
    {
        let start = attrs
            .get("numbering-start")
            .and_then(|n| n.parse::<u16>().ok())
            .filter(|n| (1..=32767).contains(n));
        return Some(
            El::new("a:buAutoNum")
                .attr("type", scheme)
                .attr_opt("startAt", start.filter(|_| first)),
        );
    }
    attrs
        .get("bullet-char")
        .and_then(|mark| custom_bullet(mark))
        .or(default)
}

pub(crate) fn custom_bullet(mark: &str) -> Option<El> {
    if mark == "none" {
        return Some(El::new("a:buNone"));
    }
    let mut chars = mark.chars();
    let first = chars.next().filter(|c| !c.is_control())?;
    chars
        .next()
        .is_none()
        .then(|| El::new("a:buChar").attr("char", first))
}

pub(crate) fn bullet_font(mark: Option<&str>) -> Option<El> {
    mark.and_then(presentlib_ir::native_shape::bullet_font_family)
        .map(|family| El::new("a:buFont").attr("typeface", family))
}

pub(crate) fn paragraph_bullet_font(ln: &LayoutNode) -> Option<El> {
    let attrs = &ln.node.attrs;
    if attrs
        .get("numbering")
        .and_then(|value| numbering_scheme(value))
        .is_some()
    {
        return None;
    }
    bullet_font(attrs.get("bullet-char").map(String::as_str))
}
