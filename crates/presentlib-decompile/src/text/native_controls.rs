use presentlib_ir::units::EMU_PER_PT;

use crate::xml_util::XmlNode;

#[derive(Debug, Clone, Default)]
pub(crate) struct NativeControls {
    pub attrs: Vec<(&'static str, String)>,
    pub incomplete: bool,
}

impl NativeControls {
    fn points(&mut self, name: &'static str, value: i64, min: i64, max: i64) {
        let points = value as f64 / f64::from(EMU_PER_PT);
        if (min as f64..=max as f64).contains(&points) {
            self.attrs.push((name, format!("{points:.6}pt")));
        } else {
            self.incomplete = true;
        }
    }

    fn text(&mut self, name: &'static str, value: &str) {
        self.attrs.push((name, value.into()));
    }
}

#[derive(PartialEq, Eq)]
struct Paragraph<'a> {
    level: i64,
    margin: Option<i64>,
    indent: Option<i64>,
    tabs: Vec<(Option<i64>, Option<&'a str>)>,
    marker: Option<(&'a str, Option<&'a str>)>,
    start: Option<i64>,
}

impl<'a> Paragraph<'a> {
    fn read(paragraph: &'a XmlNode) -> Self {
        let props = paragraph.child("pPr");
        let numbering = props.and_then(|p| p.child("buAutoNum"));
        let marker = if let Some(numbering) = numbering {
            Some(("numbering", numbering.attr("type")))
        } else if let Some(bullet) = props.and_then(|p| p.child("buChar")) {
            Some(("bullet-char", bullet.attr("char")))
        } else {
            props
                .and_then(|p| p.child("buNone"))
                .map(|_| ("bullet-char", Some("none")))
        };
        Self {
            level: props.and_then(|p| p.attr_i64("lvl")).unwrap_or(0),
            margin: props.and_then(|p| p.attr_i64("marL")),
            indent: props.and_then(|p| p.attr_i64("indent")),
            tabs: props
                .and_then(|p| p.child("tabLst"))
                .into_iter()
                .flat_map(|list| list.children_named("tab"))
                .map(|tab| (tab.attr_i64("pos"), tab.attr("algn")))
                .collect(),
            marker,
            start: numbering.and_then(|node| node.attr_i64("startAt")),
        }
    }

    fn default_margin(&self) -> i64 {
        16 * (self.level.clamp(0, 8) + 1) * EMU_PER_PT as i64
    }
}

pub(super) fn read(body: &XmlNode, list: bool) -> NativeControls {
    let mut controls = NativeControls::default();
    if let Some(props) = body.child("bodyPr") {
        if let Some(warp) = props.child("prstTxWarp") {
            if let Some(preset) = warp
                .attr("prst")
                .and_then(presentlib_ir::native_text::warp_html_name)
            {
                controls.text("text-warp", preset);
                if let Some(adjustments) = warp.child("avLst") {
                    let mut supported_adjustments: Vec<(&str, String)> = Vec::new();
                    for guide in adjustments.children_named("gd") {
                        let (Some(name), Some(value)) = (
                            guide.attr("name"),
                            guide.attr("fmla").and_then(|f| f.strip_prefix("val ")),
                        ) else {
                            controls.incomplete = true;
                            continue;
                        };
                        if !presentlib_ir::native_text::warp_adjustment_name(name)
                            || supported_adjustments.iter().any(|(seen, _)| *seen == name)
                        {
                            controls.incomplete = true;
                            continue;
                        }
                        match value.parse::<i64>() {
                            Ok(value @ 0..=100_000) => supported_adjustments
                                .push((name, format!("{}%", value as f64 / 1000.0))),
                            _ => controls.incomplete = true,
                        }
                    }
                    if !supported_adjustments.is_empty() {
                        controls.attrs.push((
                            "text-warp-adjustment",
                            supported_adjustments
                                .into_iter()
                                .map(|(name, value)| format!("{name}={value}"))
                                .collect::<Vec<_>>()
                                .join(","),
                        ));
                    }
                }
            } else {
                controls.incomplete = true;
            }
        }
        match props.attr_i64("numCol") {
            Some(count @ 1..=16) => controls.text("text-columns", &count.to_string()),
            Some(_) => controls.incomplete = true,
            None => {}
        }
        if let Some(gap) = props.attr_i64("spcCol") {
            controls.points("text-column-gap", gap, 0, 1000);
        }
        match props.attr("vert") {
            Some("vert") => controls.text("text-writing", "vertical"),
            Some("vert270") => controls.text("text-writing", "vertical-270"),
            Some("wordArtVert") => controls.text("text-writing", "stacked"),
            None | Some("horz") => {}
            Some(_) => controls.incomplete = true,
        }
    }
    let paragraphs: Vec<_> = body
        .children_named("p")
        .filter(|p| !p.text_content().trim().is_empty() || p.child("br").is_some())
        .map(Paragraph::read)
        .collect();
    let Some(first) = paragraphs.first() else {
        return controls;
    };
    let default_indent = -12 * EMU_PER_PT as i64;
    let native_margin = list
        && paragraphs
            .iter()
            .all(|p| p.margin == Some(p.default_margin()));
    let native_indent = list && paragraphs.iter().all(|p| p.indent == Some(default_indent));
    if !native_margin && let Some(margin) = first.margin {
        controls.points("paragraph-margin", margin, 0, 1000);
    }
    if !native_indent && let Some(indent) = first.indent {
        if indent < 0 {
            controls.points("hanging-indent", indent.saturating_neg(), 0, 1000);
        } else {
            controls.points("first-line-indent", indent, 0, 1000);
        }
    }
    read_tabs(&mut controls, &first.tabs);
    read_marker(&mut controls, first, list);
    controls.incomplete |= paragraphs.iter().skip(1).any(|p| {
        (!native_margin && p.margin != first.margin)
            || (!native_indent && p.indent != first.indent)
            || p.tabs != first.tabs
            || ((!list || p.level == 0) && (p.marker != first.marker || p.start.is_some()))
    });
    controls
}

fn read_tabs(controls: &mut NativeControls, tabs: &[(Option<i64>, Option<&str>)]) {
    let stops: Option<Vec<_>> = tabs
        .iter()
        .map(|&(position, align)| {
            let position = position? as f64 / f64::from(EMU_PER_PT);
            let align = match align.unwrap_or("l") {
                "l" => "left",
                "ctr" => "center",
                "r" => "right",
                "dec" => "decimal",
                _ => return None,
            };
            (0.0..=4000.0)
                .contains(&position)
                .then(|| format!("{position:.6}pt:{align}"))
        })
        .collect();
    match stops {
        Some(stops) if (1..=32).contains(&stops.len()) => {
            controls.text("tab-stops", &stops.join(","));
        }
        Some(stops) if stops.is_empty() => {}
        _ => controls.incomplete = true,
    }
}

fn read_marker(controls: &mut NativeControls, first: &Paragraph<'_>, list: bool) {
    match first.marker {
        Some(("numbering", Some(scheme))) => {
            let value = match scheme {
                "arabicPeriod" => "decimal",
                "arabicParenR" => "decimal-paren",
                "alphaLcPeriod" => "lower-alpha",
                "alphaUcPeriod" => "upper-alpha",
                "romanLcPeriod" => "lower-roman",
                "romanUcPeriod" => "upper-roman",
                _ => {
                    controls.incomplete = true;
                    return;
                }
            };
            // For ordinary lists the HTML type and start already reproduce the native numbering.
            if list && value != "decimal-paren" && first.start != Some(1) {
                return;
            }
            controls.text("numbering", value);
            if let Some(start @ 1..=32767) = first.start {
                controls.text("numbering-start", &start.to_string());
            }
        }
        Some(("bullet-char", Some("•" | "–"))) if list => {}
        Some(("bullet-char", Some(mark))) if mark == "none" || mark.chars().count() == 1 => {
            controls.text("bullet-char", mark);
        }
        None => {}
        _ => controls.incomplete = true,
    }
}
