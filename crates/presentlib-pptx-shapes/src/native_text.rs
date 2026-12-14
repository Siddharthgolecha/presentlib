use presentlib_ir::units::pt_to_emu;
use presentlib_layout::LayoutNode;
use presentlib_xml::El;

pub(crate) fn length(ln: &LayoutNode, name: &str, min: f32, max: f32) -> Option<i64> {
    points(ln.node.attrs.get(name)?, min, max)
}

fn points(value: &str, min: f32, max: f32) -> Option<i64> {
    let value = value.trim();
    let pt: f32 = value.strip_suffix("pt").unwrap_or(value).parse().ok()?;
    (min..=max).contains(&pt).then(|| pt_to_emu(pt))
}

pub(crate) fn apply_body(pr: El, ln: &LayoutNode) -> El {
    let writing = match ln.node.attrs.get("text-writing").map(String::as_str) {
        Some("vertical") => Some("vert"),
        Some("vertical-270") => Some("vert270"),
        Some("stacked") => Some("wordArtVert"),
        _ => None,
    };
    let columns = ln
        .node
        .attrs
        .get("text-columns")
        .and_then(|n| n.parse::<u8>().ok())
        .filter(|n| (1..=16).contains(n));
    pr.attr_opt("vert", writing)
        .attr_opt("numCol", columns)
        .attr_opt("spcCol", length(ln, "text-column-gap", 0.0, 1000.0))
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

pub(crate) fn tabs(ln: &LayoutNode) -> Option<El> {
    let mut stops = ln
        .node
        .attrs
        .get("tab-stops")?
        .split(',')
        .take(32)
        .filter_map(|stop| {
            let (pos, align) = stop.trim().split_once(':').unwrap_or((stop, "left"));
            let align = match align.trim() {
                "left" => "l",
                "center" => "ctr",
                "right" => "r",
                "decimal" => "dec",
                _ => return None,
            };
            Some((points(pos, 0.0, 4000.0)?, align))
        })
        .collect::<Vec<_>>();
    stops.sort_by_key(|v| v.0);
    stops.dedup_by_key(|v| v.0);
    (!stops.is_empty()).then(|| {
        El::new("a:tabLst").children(
            stops
                .into_iter()
                .map(|(pos, align)| El::new("a:tab").attr("pos", pos).attr("algn", align)),
        )
    })
}

pub(crate) fn bullet(ln: &LayoutNode, default: Option<El>, first: bool) -> Option<El> {
    let attrs = &ln.node.attrs;
    if let Some(style) = attrs.get("numbering") {
        let scheme = match style.as_str() {
            "decimal" => Some("arabicPeriod"),
            "decimal-paren" => Some("arabicParenR"),
            "lower-alpha" => Some("alphaLcPeriod"),
            "upper-alpha" => Some("alphaUcPeriod"),
            "lower-roman" => Some("romanLcPeriod"),
            "upper-roman" => Some("romanUcPeriod"),
            _ => None,
        };
        if let Some(scheme) = scheme {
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
    }
    if let Some(mark) = attrs.get("bullet-char") {
        if mark == "none" {
            return Some(El::new("a:buNone"));
        }
        let mut chars = mark.chars();
        if let Some(first) = chars.next().filter(|c| !c.is_control())
            && chars.next().is_none()
        {
            return Some(El::new("a:buChar").attr("char", first));
        }
    }
    default
}
