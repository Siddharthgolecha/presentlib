//! Non-fatal HTML advisory diagnostics for unsupported standard HTML5 elements and attributes.

use presentlib_ir::{
    Diagnostic, DiagnosticLevel, RawElement, RawNode, ShapeKind, SlideSize, SmartArtColorScheme,
    SmartArtKind, SmartArtQuickStyle, Theme,
    icons::{icon_svg_inner, icon_typo_suggestion},
};

use super::chart::{chart_kind_attribute, parse_chart_ex_name, parse_chart_kind};
use super::util::first_attribute;

/// Collect advisory diagnostics for unsupported standard HTML tags and attributes in a slide subtree.
pub(super) fn collect_slide_advisories(
    el: &RawElement,
    slide: usize,
    out: &mut Vec<Diagnostic>,
    theme: &Theme,
) {
    check_element(el, Some(slide), out, theme);
    collect_html_advisories(&el.children, Some(slide), out, theme);
}

fn collect_html_advisories(
    nodes: &[RawNode],
    slide_index: Option<usize>,
    out: &mut Vec<Diagnostic>,
    theme: &Theme,
) {
    for node in nodes {
        let RawNode::Element(el) = node else {
            continue;
        };
        if el.tag == "details" && el.attrs.contains_key("static") {
            check_attributes(el, &mut |message| {
                out.push(advisory(slide_index, el, message));
            });
            let mut summary_seen = false;
            for child in &el.children {
                if let RawNode::Element(summary) = child
                    && summary.tag == "summary"
                    && !summary_seen
                {
                    summary_seen = true;
                    check_attributes(summary, &mut |message| {
                        out.push(advisory(slide_index, summary, message));
                    });
                    collect_html_advisories(&summary.children, slide_index, out, theme);
                } else if el.attrs.contains_key("open") {
                    collect_html_advisories(std::slice::from_ref(child), slide_index, out, theme);
                }
            }
            continue;
        }
        check_element(el, slide_index, out, theme);
        if !matches!(
            el.tag.as_str(),
            "svg" | "style" | "script" | "math" | "m" | "diagram" | "codeblock" | "pre"
        ) {
            collect_html_advisories(&el.children, slide_index, out, theme);
        }
    }
}

// Keep the supported-tag advisory map exhaustive alongside its attribute checks.
#[allow(clippy::too_many_lines)]
fn check_element(
    el: &RawElement,
    slide_index: Option<usize>,
    out: &mut Vec<Diagnostic>,
    theme: &Theme,
) {
    let tag = el.tag.as_str();
    if let Some(reason) = unsupported_tag_reason(tag) {
        out.push(advisory(
            slide_index,
            el,
            format!("HTML element <{tag}> is not natively supported in PowerPoint: {reason}"),
        ));
        return;
    }

    if tag == "input" {
        let kind = el
            .attrs
            .get("type")
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_else(|| "text".to_string());
        if kind != "checkbox" {
            out.push(advisory(
                slide_index,
                el,
                format!(
                    "HTML <input type=\"{kind}\"> is not natively supported; only type=\"checkbox\" compiles to editable shapes"
                ),
            ));
            return;
        }
    }

    if !is_known_tag(tag) && !el.attrs.contains_key("p-extension") {
        let message = if tag.contains('-') {
            format!("Undefined component <{tag}> was lowered as a generic box")
        } else {
            format!("HTML element <{tag}> is not recognized and was lowered as a generic box")
        };
        out.push(advisory(slide_index, el, message));
        return;
    }
    let mut report = |message| out.push(advisory(slide_index, el, message));
    match tag {
        "style" => report("<style> inside <slide> is ignored. Move it to deck level.".into()),
        "script" if !el.is_json_data_block() => {
            report("<script> inside <slide> has no slide scope. Move it to deck level.".into());
        }
        "chart" => {
            check_value(
                chart_kind_attribute(el),
                tag,
                "using column",
                |v| parse_chart_kind(v).is_some() || parse_chart_ex_name(v).is_some(),
                &mut report,
            );
            if chart_kind_attribute(el).is_some_and(|(_, kind)| {
                parse_chart_ex_name(kind) == Some(presentlib_ir::ChartExKind::Sunburst)
            }) {
                for message in super::chart::sunburst_diagnostics(el) {
                    report(message.into());
                }
            }
        }
        "smartart" => {
            check_value(
                first_attribute(el, &["type", "kind", "layout"]),
                tag,
                "using chevron",
                |v| SmartArtKind::parse(v).is_some(),
                &mut report,
            );
            check_value(
                first_attribute(el, &["quick-style", "preset"]),
                tag,
                "using the default quick style",
                |v| SmartArtQuickStyle::parse(v).is_some(),
                &mut report,
            );
            check_value(
                first_attribute(el, &["color-scheme", "scheme"]),
                tag,
                "using the default colour scheme",
                |v| SmartArtColorScheme::parse(v).is_some(),
                &mut report,
            );
        }
        "shape" => {
            check_value(
                first_attribute(el, &["kind", "shape", "type"]),
                tag,
                "using rect",
                |v| ShapeKind::parse_html_name(v).is_some(),
                &mut report,
            );
            if el
                .attrs
                .get(presentlib_ir::freeform::ATTRIBUTE)
                .is_some_and(|value| {
                    presentlib_ir::freeform::FreeformGeometry::parse(value).is_none()
                })
            {
                report("Invalid freeform-geometry on <shape>; drawing the preset shape".into());
            }
            if el
                .attrs
                .get(presentlib_ir::freeform::NATIVE_ATTRIBUTE)
                .is_some_and(|value| {
                    presentlib_ir::freeform::NativeGeometryMetadata::parse(value).is_none()
                })
            {
                report(
                    "Invalid native-geometry on <shape>; native guides and handles will be omitted"
                        .into(),
                );
            }
        }
        "icon" => {
            if let Some((_, name)) = first_attribute(el, &["name"])
                && icon_svg_inner(name).is_none()
            {
                let hint = icon_typo_suggestion(name)
                    .map_or_else(String::new, |known| format!(". Did you mean '{known}'?"));
                report(format!(
                    "Unknown name='{name}' on <icon> (the icon will not render){hint}"
                ));
            }
        }
        _ => {}
    }
    check_value(
        first_attribute(el, &["text-style"]),
        tag,
        "using inherited typography",
        |v| theme.text_styles.contains_key(v),
        &mut report,
    );
    if tag != "svg" {
        check_attributes(el, &mut report);
    }
}

fn check_value(
    attr: Option<(&str, &str)>,
    tag: &str,
    fallback: &str,
    valid: impl FnOnce(&str) -> bool,
    report: &mut impl FnMut(String),
) {
    if let Some((name, value)) = attr
        && !valid(value)
    {
        report(format!("Unknown {name}='{value}' on <{tag}> ({fallback})"));
    }
}

pub(super) fn check_deck_attributes(el: &RawElement, out: &mut Vec<Diagnostic>) {
    let mut report = |message| out.push(advisory(None, el, message));
    check_value(
        first_attribute(el, &["theme"]),
        "deck",
        "using the default theme",
        |v| Theme::named(v).is_some(),
        &mut report,
    );
    check_value(
        first_attribute(el, &["size"]),
        "deck",
        "using 16:9",
        |v| SlideSize::try_parse(v).is_some(),
        &mut report,
    );
    check_value(
        first_attribute(el, &["start-slide-number"]),
        "deck",
        "using the default starting slide number 1",
        |v| v.parse::<u16>().is_ok_and(|n| n <= 32_767),
        &mut report,
    );
    check_value(
        first_attribute(el, &["footers"]),
        "deck",
        "use footers=\"template\" or footers=\"none\"; no template footers are added",
        |v| parse_template_footers(v).is_some(),
        &mut report,
    );
    check_value(
        first_attribute(el, &["bind"]),
        "deck",
        "use bind=\"auto\" or bind=\"explicit\"; only explicit placeholder bindings apply",
        |v| parse_bind(v).is_some(),
        &mut report,
    );
    check_value(
        first_attribute(el, &["template-fidelity"]),
        "deck",
        "use template-fidelity=\"on\" or template-fidelity=\"off\"; the template conformance checks stay on",
        |v| parse_switch(v).is_some(),
        &mut report,
    );
    for name in ["kiosk", "show-loop"] {
        check_value(
            el.attrs.get(name).map(|value| (name, value.as_str())),
            "deck",
            "use true or false",
            |value| parse_switch(value).is_some(),
            &mut report,
        );
    }
    check_attributes(el, &mut report);
}

/// An on/off attribute value: `Some(true)` for on, `Some(false)` for off.
pub(super) fn parse_switch(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "on" | "true" | "yes" => Some(true),
        "off" | "false" | "no" => Some(false),
        _ => None,
    }
}

/// `<deck bind="...">`: `Some(true)` binds slides to template placeholders automatically.
pub(super) fn parse_bind(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "auto" => Some(true),
        "explicit" | "none" | "" => Some(false),
        _ => None,
    }
}

/// `<deck footers="...">`: `Some(true)` adds template footers, `Some(false)` leaves them out.
pub(super) fn parse_template_footers(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "template" => Some(true),
        "none" | "" => Some(false),
        _ => None,
    }
}

// Attributes read by lowering, styling, and native output. Extension elements own their
// attributes, and data-* remains available for author-defined CSS selector hooks.
const KNOWN_ATTRIBUTES: &str = "
advance-after advance-on-click align align-items align-self allow-offslide alt animate
animate-group aria-hidden aria-label arrow arrow-end arrow-end-length arrow-end-width arrow-start
arrow-start-length arrow-start-width assistant author autofit autoplay autoscale axis background
background-audio background-audio-loop background-audio-slides bg bin-width bind border border-bottom-color
border-color border-left-color border-radius border-right-color border-top-color border-width borders
bullet-char caption-placement categories cellpadding cellspacing chart-type checked cite class code-theme col-widths
color color-scheme colors cols colspan column-gap column_gap columns company corner-adjustment
crop dashed datetime decorative default description dir direction disabled display-eq display-r2 download
dx dy elbow-bend engine fill first-angle first-line-indent fit flex font font-family font-size footers
font-weight for format freeform-geometry from from-anchor from-site gap gap-width gridline-color gridline-dash gridline-width
gridlines group h guidance-from hanging-indent header-fill header_fill headers height hidden high highlight
highlight-lines hole href id image img indent item-gap justify justify-content keywords kind label
connect-points label-color label-interval label-points label-position label-size labels lang language layout left left-label line line-cap
line-height line-join line-numbers line-width line_numbers loading log-base loop low
major-gridlines major-interval major-tick major-tick-mark major-unit margin margin-bottom margin-top marker mask-path mask-polygon master max media min
margin-block margin-block-end margin-block-start margin-inline margin-inline-end margin-inline-start
minor-gridlines minor-interval minor-tick minor-tick-direction minor-tick-mark minor-unit minus
morph-id multiple muted name namespace no-footer no-header no-master no-return-to-zoom notes numbering
native-geometry numbering-start opacity open optimum order orientation output padding paragraph-margin path period
native-view pitch placeholder plus point points pos position poster pptx preset preview private quartile-method quick-style radius roll
readonly rel required reversed role routing row-gap row_gap rows rowspan rtl scale scale-mode
padding-block padding-block-end padding-block-start padding-inline padding-inline-end padding-inline-start
scheme scope secondary-axis series shaft-adjustment shape show-legend show-master-artwork
yaw show-percent show-values size sizes slide slide-number slot smartart smooth span src srclang srcset start
start-slide-number stroke-width stroke_width style subject tab-stops tabindex target template template-exception template-fidelity kiosk show-loop text text-align
text-column-gap text-columns text-style text-writing text-warp text-warp-adjustment theme thickness tick-direction tip-adjustment
title to to-anchor to-site top top-label total track transition transition-dir transition-direction
transition-duration transition-option transition-sound transition-speed type valign value values
variant vertical vertical-align viewbox visible w weight width wrap x x-axis x-axis-labels
x-values x1 x2 xmlns y y-axis y-axis-labels y1 y2 zebra
";

const CSS_PROPERTIES_NOT_HTML_ATTRIBUTES: &[&str] = &[
    "box-shadow",
    "min-width",
    "max-width",
    "min-height",
    "max-height",
    "border-top",
    "border-right",
    "border-bottom",
    "border-left",
    "padding-top",
    "padding-right",
    "padding-bottom",
    "padding-left",
    "padding-inline",
    "padding-inline-start",
    "padding-inline-end",
    "padding-block",
    "padding-block-start",
    "padding-block-end",
    "margin-right",
    "margin-left",
    "margin-inline",
    "margin-inline-start",
    "margin-inline-end",
    "margin-block",
    "margin-block-start",
    "margin-block-end",
    "grid-template-columns",
    "grid-template-rows",
];

fn unknown_attribute(tag: &str, name: &str) -> Option<Option<&'static str>> {
    match (tag, name) {
        ("details", "open" | "static") => return None,
        ("chart", "data-labels") => return Some(Some("show-values")),
        ("axis", "ticks") => return Some(Some("major-interval")),
        ("series", "bar") => return Some(Some("kind")),
        _ => {}
    }
    if name.starts_with("data-")
        || name.starts_with("aria-")
        || name.starts_with("animate-")
        || name.starts_with("pptx-")
    {
        return None;
    }
    if KNOWN_ATTRIBUTES
        .split_ascii_whitespace()
        .any(|known| known == name)
    {
        return None;
    }
    Some(
        KNOWN_ATTRIBUTES
            .split_ascii_whitespace()
            .find(|known| adjacent_swap(name, known)),
    )
}

fn check_attributes(el: &RawElement, report: &mut impl FnMut(String)) {
    let tag = el.tag.as_str();
    let mut names: Vec<_> = el.attrs.keys().map(String::as_str).collect();
    names.sort_unstable();
    for name in names {
        match (tag, name) {
            ("br", "soft") => {}
            ("img" | "image" | "picture" | "svg", "crop") if el.attrs.get(name).is_some_and(|value| super::util::parse_crop_rect(value).is_none()) => {
                report("Invalid crop rectangle; use one to four fractions or percentages with a nonempty source area.".into());
            }
            ("tr", name) if name.starts_with("reveal-") || name.starts_with("animate-") || name == "animate" => {
                report(format!("'{name}' on <tr> is ignored. Animate the <table> or use separate objects to reveal rows."));
            }
            ("img" | "image" | "picture", "mask-polygon")
                if el.attrs.get(name).is_some_and(|value| presentlib_ir::picture_mask::PictureMask::parse(value).is_none()) =>
            {
                report("Invalid mask-polygon on picture; expected width,height followed by at least three x,y points inside the bounds.".into());
            }
            ("img" | "image" | "picture", "mask-path")
                if el.attrs.get(name).is_some_and(|value| presentlib_ir::picture_mask::PictureMask::parse_path(value).is_none()) =>
            {
                report("Invalid mask-path on picture; expected closed M/L/Q/C/A paths separated by '|', with bounded integer coordinates and numeric DrawingML arc parameters.".into());
            }
            ("img" | "image" | "picture", "mask-path")
                if el.attrs.get(name).and_then(|value| presentlib_ir::picture_mask::PictureMask::parse_path(value)).is_some_and(|mask| mask.paths.len() > 1) =>
            {
                report("Compound mask-path uses even-odd holes in SVG preview; PowerPoint DrawingML preserves separate paths but does not define them as a knockout.".into());
            }
            ("img" | "image" | "picture", "native-geometry")
                if el.attrs.get(name).is_some_and(|value| {
                    presentlib_ir::freeform::NativeGeometryMetadata::parse(value).is_none()
                }) =>
            {
                report(
                    "Invalid native-geometry on picture; adjustment values, guides, and handles will be omitted".into(),
                );
            }
            ("slide", "theme" | "size") => {
                report(format!("'{name}' on <slide> is ignored. Set it on <deck>."));
            }
            ("box", "layout") => report(
                "'layout' on <box> is ignored. Use a container such as <row> or <column>.".into(),
            ),
            (_, name) if CSS_PROPERTIES_NOT_HTML_ATTRIBUTES.contains(&name) => report(format!(
                "CSS property '{name}' on <{tag}> is ignored as an attribute. Use a stylesheet or style=\"…\"."
            )),
            ("chart", "labels") if el.attrs.get(name).is_some_and(|value| {
                matches!(value.trim().to_ascii_lowercase().as_str(), "true" | "false")
            }) => report("Boolean 'labels' on <chart> is read as a category label. Did you mean 'show-values'?".into()),
            _ if is_known_tag(tag) && !el.attrs.contains_key("p-extension") => {
                if let Some(hint) = unknown_attribute(tag, name) {
                    let hint = hint.map_or_else(String::new, |correct| format!(" Did you mean '{correct}'?"));
                    report(format!("Unrecognized attribute '{name}' on <{tag}>.{hint}"));
                }
            }
            _ => {}
        }
    }
}

fn adjacent_swap(name: &str, correct: &str) -> bool {
    let name = name.as_bytes();
    let correct = correct.as_bytes();
    if name.len() != correct.len() {
        return false;
    }
    let Some(at) = name.iter().zip(correct).position(|(a, b)| a != b) else {
        return false;
    };
    at + 1 < name.len()
        && name[at] == correct[at + 1]
        && name[at + 1] == correct[at]
        && name[at + 2..] == correct[at + 2..]
}

fn advisory(slide: Option<usize>, el: &RawElement, message: String) -> Diagnostic {
    Diagnostic {
        slide,
        node_id: el.attrs.get("id").cloned(),
        level: DiagnosticLevel::Advisory,
        message,
        span: Some(el.span),
    }
}

fn unsupported_tag_reason(tag: &str) -> Option<&'static str> {
    match tag {
        "form" => Some("form containers are lowered as generic boxes without submission behavior"),
        "select" | "option" | "optgroup" | "datalist" => {
            Some("interactive dropdown controls are lowered as generic boxes")
        }
        "textarea" => Some("multiline form inputs are lowered as generic boxes"),
        "button" => Some(
            "interactive buttons are lowered as generic boxes; use <shape> or <a> for styled actions",
        ),
        "canvas" => Some("canvas drawing is not executed; use inline <svg>, <chart>, or <shape>"),
        "iframe" | "object" | "embed" => {
            Some("embedded browser frames/objects cannot be exported to native PowerPoint")
        }
        "dialog" => Some("modal dialogs are lowered as generic boxes"),
        "details" | "summary" => {
            Some("interactive disclosure widgets are rendered expanded as static boxes")
        }
        _ => None,
    }
}

const KNOWN_TAGS: &[&str] = &[
    "html",
    "head",
    "body",
    "deck",
    "slide",
    "section",
    "custom-show",
    "layout",
    "slot",
    "style",
    "script",
    "link",
    "meta",
    "title",
    "notes",
    "component",
    "template",
    "include",
    "import",
    "row",
    "col",
    "column",
    "grid",
    "stack",
    "box",
    "div",
    "card",
    "group",
    "header",
    "footer",
    "main",
    "article",
    "aside",
    "nav",
    "address",
    "figure",
    "figcaption",
    "blockquote",
    "dl",
    "dt",
    "dd",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "p",
    "text",
    "span",
    "subtitle",
    "caption",
    "b",
    "strong",
    "i",
    "em",
    "u",
    "s",
    "del",
    "ins",
    "code",
    "mark",
    "sup",
    "sub",
    "small",
    "kbd",
    "samp",
    "var",
    "abbr",
    "cite",
    "q",
    "time",
    "wbr",
    "br",
    "a",
    "ul",
    "ol",
    "li",
    "bullets",
    "shape",
    "img",
    "image",
    "picture",
    "source",
    "track",
    "connector",
    "hr",
    "divider",
    "spacer",
    "math",
    "m",
    "codeblock",
    "pre",
    "diagram",
    "svg",
    "icon",
    "video",
    "model3d",
    "audio",
    "chart",
    "categories",
    "datalabels",
    "data-labels",
    "plot_area",
    "data_table",
    "data-table",
    "data-bar",
    "slide-number",
    "slide-count",
    "plot-area",
    "ref-line",
    "reference-line",
    "error-bars",
    "chart-callout",
    "series",
    "axis",
    "legend",
    "trendline",
    "callout",
    "entry",
    "smartart",
    "item",
    "table",
    "thead",
    "tbody",
    "tfoot",
    "tr",
    "th",
    "td",
    "colgroup",
    "bar",
    "sparkline",
    "zoom",
    "progress",
    "meter",
    "fieldset",
    "label",
    "input",
];

fn is_known_tag(tag: &str) -> bool {
    KNOWN_TAGS.contains(&tag)
}

/// Report native properties that cannot be interpreted or shown in a static preview.
pub(super) fn collect_native_advisories(
    node: &presentlib_ir::Node,
    slide: usize,
    out: &mut Vec<Diagnostic>,
) {
    use presentlib_ir::native_feature::{Support, group_overrides_trigger, support};
    let mut report = |message| {
        out.push(Diagnostic {
            level: DiagnosticLevel::Advisory,
            slide: Some(slide),
            node_id: node.id.clone(),
            span: node.span,
            message,
        });
    };
    if node.attrs.contains_key("p-extension") {
        report(format!(
            "extension '<{}>' requires a registered native host",
            node.tag
        ));
    }
    let mut attributes: Vec<_> = node.attrs.iter().collect();
    attributes.sort_unstable_by_key(|(name, _)| name.as_str());
    for (name, value) in attributes {
        match support(node, name, value) {
            Some(Support::Unsupported) => {
                report(format!(
                    "unsupported native control '{name}={value}' on <{}>",
                    node.tag
                ));
            }
            Some(Support::Approximated) if name.starts_with("animate") => {
                report(format!(
                    "'{name}' plays in PowerPoint; static previews show all objects"
                ));
            }
            Some(Support::Approximated) => {
                report(format!("'{name}' is approximated in static preview"));
            }
            _ => {}
        }
    }
    if group_overrides_trigger(node) {
        report("animate-group takes precedence over after-previous timing".into());
    }
    for child in node.children() {
        collect_native_advisories(child, slide, out);
    }
}

#[cfg(test)]
mod tests {
    use super::{CSS_PROPERTIES_NOT_HTML_ATTRIBUTES, KNOWN_ATTRIBUTES, unknown_attribute};

    #[test]
    fn logical_spacing_names_are_css_properties_not_html_attributes() {
        for name in [
            "margin-inline",
            "margin-inline-start",
            "margin-inline-end",
            "margin-block",
            "margin-block-start",
            "margin-block-end",
            "padding-inline",
            "padding-inline-start",
            "padding-inline-end",
            "padding-block",
            "padding-block-start",
            "padding-block-end",
        ] {
            assert!(
                KNOWN_ATTRIBUTES
                    .split_ascii_whitespace()
                    .any(|known| known == name)
            );
            assert!(CSS_PROPERTIES_NOT_HTML_ATTRIBUTES.contains(&name));
            assert_eq!(unknown_attribute("box", name), None);
        }
    }
}
