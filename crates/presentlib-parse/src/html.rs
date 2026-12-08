use std::collections::HashMap;
use std::path::Path;

use presentlib_ir::{
    Animation, AnimationKind, AxisPos, BulletItem, BulletMarker, ChartAxis, ChartKind, ChartLegend,
    ChartSeries, ChartSpec, DataLabels, Deck, HAlign, ImageFit, LegendPos, Node, NodeKind,
    PlotArea, RawElement as Element, RawNode as DomNode, RichSpan, ShapeKind, Slide, SlideSize,
    SourceSpan, TableBorder, TableCell, TextField, Transition, TransitionKind,
};

use crate::ParseError;
use crate::css::{parse_declarations, parse_stylesheet};

const VOID_TAGS: &[&str] = &[
    "img",
    "image",
    "hr",
    "divider",
    "br",
    "link",
    "meta",
    "spacer",
    "slot",
    "include",
    "slide-number",
    "slide-count",
];

pub fn parse_deck(source: &str, base_dir: Option<&Path>) -> Result<Deck, ParseError> {
    let mut parser = HtmlParser::new(source);
    let parsed_roots = parser.parse_nodes(None)?;
    let raw_roots = resolve_includes(&parsed_roots, base_dir, 0)?;
    #[cfg(feature = "script")]
    let roots = {
        let mut preloaded = HtmlParser::new(presentlib_script::STDLIB_HTML).parse_nodes(None)?;
        collect_linked_components(&raw_roots, base_dir, &mut preloaded)?;
        presentlib_script::expand_dom_with_stdlib(&raw_roots, &preloaded, base_dir)?
    };
    #[cfg(not(feature = "script"))]
    let roots = raw_roots;

    let mut deck = Deck::default();

    // Find <deck> element (either at top level or inside <html>/<body>)
    let deck_el = find_element_recursive(&roots, "deck");
    let elements_to_scan: &[DomNode] = match deck_el {
        Some(el) => {
            if let Some(title) = el.attrs.get("title") {
                deck.title = Some(title.clone());
            }
            if let Some(theme) = el.attrs.get("theme") {
                deck.theme = theme.clone();
            }
            if let Some(size) = el.attrs.get("size") {
                deck.size = SlideSize::parse(size);
            }
            &el.children
        }
        None => &roots,
    };

    // Collect <style>, <link rel="stylesheet">, deck-level <header>/<footer>, and <slide>
    let mut deck_header: Vec<Node> = Vec::new();
    let mut deck_footer: Vec<Node> = Vec::new();
    collect_deck_items(
        elements_to_scan,
        base_dir,
        &mut deck,
        &mut deck_header,
        &mut deck_footer,
    )?;

    Ok(deck)
}

fn resolve_includes(
    nodes: &[DomNode],
    base_dir: Option<&Path>,
    depth: usize,
) -> Result<Vec<DomNode>, ParseError> {
    if depth > 16 {
        return Err(ParseError::Html {
            line: 0,
            col: 0,
            message: "maximum <include> nesting depth (16) exceeded — check for circular includes"
                .to_string(),
        });
    }
    let mut out = Vec::with_capacity(nodes.len());
    for node in nodes {
        match node {
            DomNode::Text(_) => out.push(node.clone()),
            DomNode::Element(el) => {
                if el.tag == "include"
                    && let Some(src) = el.attrs.get("src")
                {
                    let path = match base_dir {
                        Some(dir) => dir.join(src),
                        None => Path::new(src).to_path_buf(),
                    };
                    let content = std::fs::read_to_string(&path).map_err(|source| ParseError::Io {
                        path: path.display().to_string(),
                        source,
                    })?;
                    let sub_nodes = HtmlParser::new(&content).parse_nodes(None)?;
                    let resolved = resolve_includes(&sub_nodes, path.parent(), depth + 1)?;
                    out.extend(resolved);
                    continue;
                }
                if el.tag == "slide"
                    && let Some(src) = el.attrs.get("src")
                {
                    let path = match base_dir {
                        Some(dir) => dir.join(src),
                        None => Path::new(src).to_path_buf(),
                    };
                    let content = std::fs::read_to_string(&path).map_err(|source| ParseError::Io {
                        path: path.display().to_string(),
                        source,
                    })?;
                    let sub_nodes = HtmlParser::new(&content).parse_nodes(None)?;
                    let resolved = resolve_includes(&sub_nodes, path.parent(), depth + 1)?;
                    let has_slide_root = resolved
                        .iter()
                        .any(|n| matches!(n, DomNode::Element(e) if e.tag == "slide"));
                    if has_slide_root {
                        for mut n in resolved {
                            if let DomNode::Element(ref mut inner) = n
                                && inner.tag == "slide"
                            {
                                for (k, v) in &el.attrs {
                                    if k != "src" {
                                        inner.attrs.entry(k.clone()).or_insert_with(|| v.clone());
                                    }
                                }
                            }
                            out.push(n);
                        }
                    } else {
                        let mut attrs = el.attrs.clone();
                        attrs.remove("src");
                        out.push(DomNode::Element(Element {
                            tag: "slide".to_string(),
                            attrs,
                            children: resolved,
                            span: el.span,
                        }));
                    }
                    continue;
                }
                let children = resolve_includes(&el.children, base_dir, depth)?;
                out.push(DomNode::Element(Element {
                    tag: el.tag.clone(),
                    attrs: el.attrs.clone(),
                    children,
                    span: el.span,
                }));
            }
        }
    }
    Ok(out)
}

#[cfg(feature = "script")]
fn collect_linked_components(
    nodes: &[DomNode],
    base_dir: Option<&Path>,
    out: &mut Vec<DomNode>,
) -> Result<(), ParseError> {
    for node in nodes {
        let DomNode::Element(el) = node else {
            continue;
        };
        if el.tag == "link"
            && el
                .attrs
                .get("rel")
                .is_some_and(|r| r.eq_ignore_ascii_case("component") || r.eq_ignore_ascii_case("components"))
            && let Some(href) = el.attrs.get("href")
        {
            let path = match base_dir {
                Some(dir) => dir.join(href),
                None => Path::new(href).to_path_buf(),
            };
            let content = std::fs::read_to_string(&path).map_err(|source| ParseError::Io {
                path: path.display().to_string(),
                source,
            })?;
            let parsed = HtmlParser::new(&content).parse_nodes(None)?;
            out.extend(parsed);
        } else {
            collect_linked_components(&el.children, base_dir, out)?;
        }
    }
    Ok(())
}

fn find_element_recursive<'a>(nodes: &'a [DomNode], tag: &str) -> Option<&'a Element> {
    for node in nodes {
        if let DomNode::Element(el) = node {
            if el.tag == tag {
                return Some(el);
            }
            if let Some(found) = find_element_recursive(&el.children, tag) {
                return Some(found);
            }
        }
    }
    None
}

fn collect_deck_items(
    nodes: &[DomNode],
    base_dir: Option<&Path>,
    deck: &mut Deck,
    deck_header: &mut Vec<Node>,
    deck_footer: &mut Vec<Node>,
) -> Result<(), ParseError> {
    for node in nodes {
        let DomNode::Element(el) = node else {
            continue;
        };
        match el.tag.as_str() {
            "html" | "head" | "body" => {
                collect_deck_items(&el.children, base_dir, deck, deck_header, deck_footer)?;
            }
            "title" => {
                if deck.title.is_none() {
                    let t = collect_plain_text(&el.children).trim().to_string();
                    if !t.is_empty() {
                        deck.title = Some(t);
                    }
                }
            }
            "style" => {
                let raw = collect_raw_text(&el.children);
                deck.stylesheets.push(parse_stylesheet(&raw));
            }
            "link" => {
                let rel = el
                    .attrs
                    .get("rel")
                    .map(|s| s.to_ascii_lowercase())
                    .unwrap_or_default();
                if (rel.is_empty() || rel == "stylesheet")
                    && let Some(href) = el.attrs.get("href")
                {
                    let css_path = match base_dir {
                        Some(dir) => dir.join(href),
                        None => Path::new(href).to_path_buf(),
                    };
                    let content =
                        std::fs::read_to_string(&css_path).map_err(|source| ParseError::Io {
                            path: css_path.display().to_string(),
                            source,
                        })?;
                    deck.stylesheets.push(parse_stylesheet(&content));
                }
            }
            "header" => {
                deck_header.extend(lower_children(&el.children)?);
            }
            "footer" => {
                deck_footer.extend(lower_children(&el.children)?);
            }
            "slide" => {
                deck.slides.push(lower_slide(el, deck_header, deck_footer)?);
            }
            _ => {}
        }
    }
    Ok(())
}

fn lower_slide(
    el: &Element,
    deck_header: &[Node],
    deck_footer: &[Node],
) -> Result<Slide, ParseError> {
    let name = el.attrs.get("name").cloned();
    let mut notes = el.attrs.get("notes").cloned();
    let no_master = el.attrs.contains_key("no-master");
    let no_header = no_master || el.attrs.contains_key("no-header");
    let no_footer = no_master || el.attrs.contains_key("no-footer");
    let mut children = Vec::new();

    if !no_header && !deck_header.is_empty() {
        children.extend(deck_header.iter().cloned());
    }

    for child in &el.children {
        if let DomNode::Element(c) = child
            && c.tag == "notes"
        {
            notes = Some(collect_plain_text(&c.children).trim().to_string());
            continue;
        }
        if let Some(node) = lower_node(child)? {
            children.push(node);
        }
    }

    if !no_footer && !deck_footer.is_empty() {
        children.extend(deck_footer.iter().cloned());
    }

    let layout = el
        .attrs
        .get("layout")
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_else(|| "column".to_string());

    let kind = match layout.as_str() {
        "row" => NodeKind::Row { children },
        "grid" => NodeKind::Grid {
            columns: parse_grid_columns(el.attrs.get("columns").map(|s| s.as_str())),
            children,
        },
        "stack" => NodeKind::Stack { children },
        _ => NodeKind::Column { children },
    };

    let transition = el.attrs.get("transition").and_then(|t| {
        let kind = match t.trim().to_ascii_lowercase().as_str() {
            "fade" => TransitionKind::Fade,
            "push" => TransitionKind::Push,
            "wipe" => TransitionKind::Wipe,
            "cut" => TransitionKind::Cut,
            "zoom" => TransitionKind::Zoom,
            _ => return None,
        };
        let duration_ms = el
            .attrs
            .get("transition-duration")
            .and_then(|d| d.trim_end_matches("ms").parse::<u32>().ok())
            .unwrap_or(500);
        Some(Transition { kind, duration_ms })
    });

    let root = build_ir_node(el, "slide", kind);
    Ok(Slide {
        name,
        notes,
        transition,
        root,
    })
}

fn lower_node(dom: &DomNode) -> Result<Option<Node>, ParseError> {
    match dom {
        DomNode::Text(t) => {
            let trimmed = t.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            Ok(Some(Node::new(
                "text",
                NodeKind::Text {
                    paragraphs: vec![vec![RichSpan::plain(trimmed)]],
                    text_style: Some("body".to_string()),
                    wrap: true,
                    autofit: false,
                },
            )))
        }
        DomNode::Element(el) => match el.tag.as_str() {
            "row" => {
                let children = lower_children(&el.children)?;
                Ok(Some(build_ir_node(el, "row", NodeKind::Row { children })))
            }
            "col" | "column" => {
                let children = lower_children(&el.children)?;
                Ok(Some(build_ir_node(
                    el,
                    "column",
                    NodeKind::Column { children },
                )))
            }
            "grid" => {
                let columns = parse_grid_columns(el.attrs.get("columns").map(|s| s.as_str()));
                let children = lower_children(&el.children)?;
                Ok(Some(build_ir_node(
                    el,
                    "grid",
                    NodeKind::Grid { columns, children },
                )))
            }
            "stack" => {
                let children = lower_children(&el.children)?;
                Ok(Some(build_ir_node(
                    el,
                    "stack",
                    NodeKind::Stack { children },
                )))
            }
            "box" | "div" | "card" | "section" | "group" => {
                let children = lower_children(&el.children)?;
                let mut node = build_ir_node(el, el.tag.as_str(), NodeKind::Box { children });
                if el.tag == "group" {
                    node.grouped = true;
                }
                Ok(Some(node))
            }
            "h1" | "h2" | "h3" | "p" | "text" | "span" | "subtitle" | "caption" => {
                let default_style = match el.tag.as_str() {
                    "h1" => Some("h1"),
                    "h2" => Some("h2"),
                    "h3" => Some("h3"),
                    "subtitle" => Some("subtitle"),
                    "caption" => Some("caption"),
                    _ => Some("body"),
                };
                let text_style = el
                    .attrs
                    .get("text-style")
                    .or_else(|| el.attrs.get("variant"))
                    .cloned()
                    .or_else(|| default_style.map(String::from));
                let wrap = el
                    .attrs
                    .get("wrap")
                    .map(|v| !v.eq_ignore_ascii_case("false"))
                    .unwrap_or(true);
                let autofit = el
                    .attrs
                    .get("autofit")
                    .map(|v| v.is_empty() || v.eq_ignore_ascii_case("true"))
                    .unwrap_or(false);
                let paragraphs = extract_rich_paragraphs(&el.children);
                Ok(Some(build_ir_node(
                    el,
                    el.tag.as_str(),
                    NodeKind::Text {
                        paragraphs,
                        text_style,
                        wrap,
                        autofit,
                    },
                )))
            }
            "ul" | "ol" | "bullets" => {
                let marker = match el.attrs.get("marker").map(|s| s.to_ascii_lowercase()) {
                    Some(m) => match m.as_str() {
                        "number" | "numbered" => BulletMarker::Number,
                        "dash" => BulletMarker::Dash,
                        "none" => BulletMarker::None,
                        _ => BulletMarker::Bullet,
                    },
                    None if el.tag == "ol" => BulletMarker::Number,
                    None => BulletMarker::Bullet,
                };
                let indent_pt = el
                    .attrs
                    .get("indent")
                    .and_then(|s| presentlib_ir::units::parse_pt(s).ok())
                    .unwrap_or(16.0);
                let item_gap_pt = el
                    .attrs
                    .get("item-gap")
                    .or_else(|| el.attrs.get("gap"))
                    .and_then(|s| presentlib_ir::units::parse_pt(s).ok())
                    .unwrap_or(6.0);
                let items = extract_bullet_items(&el.children);
                Ok(Some(build_ir_node(
                    el,
                    el.tag.as_str(),
                    NodeKind::Bullets {
                        items,
                        marker,
                        indent_pt,
                        item_gap_pt,
                    },
                )))
            }
            "shape" => {
                let shape = match el
                    .attrs
                    .get("kind")
                    .or_else(|| el.attrs.get("shape"))
                    .map(|s| s.to_ascii_lowercase())
                    .as_deref()
                {
                    Some("rounded") => ShapeKind::Rounded,
                    Some("ellipse") => ShapeKind::Ellipse,
                    Some("circle") => ShapeKind::Circle,
                    Some("chevron") => ShapeKind::Chevron,
                    Some("pentagon") => ShapeKind::Pentagon,
                    Some("arrow") => ShapeKind::Arrow,
                    Some("triangle") => ShapeKind::Triangle,
                    Some("diamond") => ShapeKind::Diamond,
                    Some("line") => ShapeKind::Line,
                    _ => ShapeKind::Rect,
                };
                let paragraphs = extract_rich_paragraphs(&el.children);
                let label = if paragraphs.is_empty()
                    || (paragraphs.len() == 1 && paragraphs[0].is_empty())
                {
                    None
                } else {
                    Some(paragraphs)
                };
                Ok(Some(build_ir_node(
                    el,
                    "shape",
                    NodeKind::Shape { shape, label },
                )))
            }
            "img" | "image" => {
                let src = el.attrs.get("src").cloned().unwrap_or_default();
                let fit = match el
                    .attrs
                    .get("fit")
                    .map(|s| s.to_ascii_lowercase())
                    .as_deref()
                {
                    Some("cover") => ImageFit::Cover,
                    Some("stretch") => ImageFit::Stretch,
                    _ => ImageFit::Contain,
                };
                Ok(Some(build_ir_node(
                    el,
                    "image",
                    NodeKind::Image { src, fit },
                )))
            }
            "hr" | "divider" => {
                let vertical = el
                    .attrs
                    .get("orientation")
                    .is_some_and(|v| v.eq_ignore_ascii_case("vertical"))
                    || el.attrs.contains_key("vertical");
                let thickness_pt = el
                    .attrs
                    .get("thickness")
                    .and_then(|s| presentlib_ir::units::parse_pt(s).ok())
                    .unwrap_or(1.0);
                Ok(Some(build_ir_node(
                    el,
                    "divider",
                    NodeKind::Divider {
                        vertical,
                        thickness_pt,
                    },
                )))
            }
            "spacer" => Ok(Some(build_ir_node(el, "spacer", NodeKind::Spacer))),
            "math" => {
                let latex = collect_raw_text(&el.children).trim().to_string();
                Ok(Some(build_ir_node(el, "math", NodeKind::Math { latex })))
            }
            "chart" => {
                let spec = parse_chart_spec(el);
                Ok(Some(build_ir_node(el, "chart", NodeKind::Chart(spec))))
            }
            "table" => {
                let borders = match el
                    .attrs
                    .get("borders")
                    .map(|s| s.to_ascii_lowercase())
                    .as_deref()
                {
                    Some("all") => TableBorder::All,
                    Some("none") => TableBorder::None,
                    _ => TableBorder::Horizontal,
                };
                let header_fill = el
                    .attrs
                    .get("header-fill")
                    .or_else(|| el.attrs.get("header_fill"))
                    .cloned();
                let zebra = el
                    .attrs
                    .get("zebra")
                    .map(|v| v.is_empty() || v.eq_ignore_ascii_case("true"))
                    .unwrap_or(false);
                let col_widths = el
                    .attrs
                    .get("col-widths")
                    .map(|s| parse_f32_list(s))
                    .unwrap_or_default();
                let mut rows = Vec::new();
                collect_table_rows(&el.children, &mut rows);
                Ok(Some(build_ir_node(
                    el,
                    "table",
                    NodeKind::Table {
                        rows,
                        col_widths,
                        borders,
                        header_fill,
                        zebra,
                    },
                )))
            }
            "style" | "script" | "notes" => Ok(None),
            other => {
                // Unknown container-like tag falls back to Box
                let children = lower_children(&el.children)?;
                Ok(Some(build_ir_node(el, other, NodeKind::Box { children })))
            }
        },
    }
}

fn parse_chart_spec(el: &Element) -> ChartSpec {
    let kind = match el
        .attrs
        .get("kind")
        .or_else(|| el.attrs.get("chart-type"))
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("bar") => ChartKind::Bar,
        Some("stacked_bar") | Some("stacked-bar") => ChartKind::StackedBar,
        Some("stacked_column") | Some("stacked-column") => ChartKind::StackedColumn,
        Some("stacked_bar_100") | Some("stacked-bar-100") => ChartKind::StackedBar100,
        Some("stacked_column_100") | Some("stacked-column-100") => ChartKind::StackedColumn100,
        Some("line") => ChartKind::Line,
        Some("area") => ChartKind::Area,
        Some("stacked_area") | Some("stacked-area") => ChartKind::StackedArea,
        Some("pie") => ChartKind::Pie,
        Some("doughnut") | Some("donut") => ChartKind::Doughnut,
        Some("scatter") => ChartKind::Scatter,
        Some("bubble") => ChartKind::Bubble,
        Some("radar") => ChartKind::Radar,
        _ => ChartKind::Column,
    };

    let mut spec = ChartSpec {
        kind,
        title: el.attrs.get("title").cloned(),
        categories: parse_str_list(
            el.attrs
                .get("categories")
                .or_else(|| el.attrs.get("labels"))
                .map(|s| s.as_str())
                .unwrap_or(""),
        ),
        colors: parse_str_list(el.attrs.get("colors").map(|s| s.as_str()).unwrap_or("")),
        hole_pct: el
            .attrs
            .get("hole")
            .and_then(|s| s.trim_end_matches('%').parse::<u32>().ok())
            .unwrap_or(65)
            .clamp(10, 90),
        gap_width: el
            .attrs
            .get("gap-width")
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(80),
        first_angle: el
            .attrs
            .get("first-angle")
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0),
        legend: ChartLegend {
            visible: el
                .attrs
                .get("show-legend")
                .map(|v| !v.eq_ignore_ascii_case("false"))
                .unwrap_or(true),
            pos: LegendPos::Bottom,
        },
        data_labels: DataLabels {
            visible: el
                .attrs
                .get("show-values")
                .map(|v| v.is_empty() || v.eq_ignore_ascii_case("true"))
                .unwrap_or(false),
            color: el.attrs.get("label-color").cloned(),
            show_percent: el
                .attrs
                .get("show-percent")
                .map(|v| v.is_empty() || v.eq_ignore_ascii_case("true"))
                .unwrap_or(false),
            format: el.attrs.get("format").cloned(),
        },
        ..Default::default()
    };

    for child in &el.children {
        let DomNode::Element(ce) = child else {
            continue;
        };
        match ce.tag.as_str() {
            "categories" => {
                let raw = collect_plain_text(&ce.children);
                spec.categories = parse_str_list(&raw);
            }
            "series" => {
                let name = ce.attrs.get("name").cloned().unwrap_or_default();
                let color = ce.attrs.get("color").cloned();
                let values = parse_f32_list(ce.attrs.get("values").map(|s| s.as_str()).unwrap_or(""));
                let x_values = parse_f32_list(
                    ce.attrs
                        .get("x")
                        .or_else(|| ce.attrs.get("x-values"))
                        .map(|s| s.as_str())
                        .unwrap_or(""),
                );
                let sizes = parse_f32_list(ce.attrs.get("sizes").map(|s| s.as_str()).unwrap_or(""));
                let show_values = ce
                    .attrs
                    .get("show-values")
                    .map(|v| !v.eq_ignore_ascii_case("false"));
                let label_color = ce.attrs.get("label-color").cloned();
                let format = ce.attrs.get("format").cloned();
                if let Some(c) = ce.attrs.get("colors")
                    && spec.colors.is_empty()
                {
                    spec.colors = parse_str_list(c);
                }
                if let Some(l) = ce.attrs.get("labels")
                    && spec.categories.is_empty()
                {
                    spec.categories = parse_str_list(l);
                }
                spec.series.push(ChartSeries {
                    name,
                    color,
                    values,
                    x_values,
                    sizes,
                    show_values,
                    label_color,
                    format,
                });
            }
            "axis" => {
                let pos = match ce
                    .attrs
                    .get("pos")
                    .map(|s| s.to_ascii_lowercase())
                    .as_deref()
                {
                    Some("bottom") | Some("x") => AxisPos::Bottom,
                    Some("top") => AxisPos::Top,
                    Some("right") => AxisPos::Right,
                    _ => AxisPos::Left,
                };
                spec.axes.push(ChartAxis {
                    pos,
                    title: ce.attrs.get("title").cloned(),
                    visible: ce
                        .attrs
                        .get("visible")
                        .map(|v| !v.eq_ignore_ascii_case("false"))
                        .unwrap_or(true),
                    gridlines: ce
                        .attrs
                        .get("gridlines")
                        .map(|v| !v.eq_ignore_ascii_case("false"))
                        .unwrap_or(true),
                    min: ce.attrs.get("min").and_then(|v| v.parse::<f32>().ok()),
                    max: ce.attrs.get("max").and_then(|v| v.parse::<f32>().ok()),
                });
            }
            "legend" => {
                spec.legend.visible = ce
                    .attrs
                    .get("visible")
                    .map(|v| !v.eq_ignore_ascii_case("false"))
                    .unwrap_or(true);
                if let Some(p) = ce.attrs.get("pos") {
                    spec.legend.pos = match p.to_ascii_lowercase().as_str() {
                        "top" => LegendPos::Top,
                        "left" => LegendPos::Left,
                        "right" => LegendPos::Right,
                        _ => LegendPos::Bottom,
                    };
                }
            }
            "datalabels" | "data-labels" => {
                spec.data_labels.visible = ce
                    .attrs
                    .get("visible")
                    .map(|v| !v.eq_ignore_ascii_case("false"))
                    .unwrap_or(true);
                if let Some(c) = ce.attrs.get("color") {
                    spec.data_labels.color = Some(c.clone());
                }
                if let Some(p) = ce.attrs.get("show-percent") {
                    spec.data_labels.show_percent = p.is_empty() || p.eq_ignore_ascii_case("true");
                }
                if let Some(f) = ce.attrs.get("format") {
                    spec.data_labels.format = Some(f.clone());
                }
            }
            "plot-area" | "plot_area" => {
                let x = ce.attrs.get("x").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.08);
                let y = ce.attrs.get("y").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.08);
                let w = ce.attrs.get("w").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.84);
                let h = ce.attrs.get("h").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.82);
                spec.plot_area = Some(PlotArea { x, y, w, h });
            }
            _ => {}
        }
    }

    // Shorthand: <chart kind="doughnut" values="14, 10, 1" colors="primary, purple, navy" />
    if spec.series.is_empty()
        && let Some(vals_raw) = el.attrs.get("values")
    {
        let values = parse_f32_list(vals_raw);
        if !values.is_empty() {
            spec.series.push(ChartSeries {
                name: el.attrs.get("name").cloned().unwrap_or_default(),
                color: None,
                values,
                x_values: Vec::new(),
                sizes: Vec::new(),
                show_values: None,
                label_color: None,
                format: None,
            });
        }
    }

    spec
}

fn parse_f32_list(raw: &str) -> Vec<f32> {
    raw.split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f32>().ok())
        .collect()
}

fn parse_str_list(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn collect_table_rows(nodes: &[DomNode], out: &mut Vec<Vec<TableCell>>) {
    for node in nodes {
        if let DomNode::Element(el) = node {
            match el.tag.as_str() {
                "thead" | "tbody" | "tfoot" => collect_table_rows(&el.children, out),
                "tr" => {
                    let mut row = Vec::new();
                    for cell_node in &el.children {
                        if let DomNode::Element(ce) = cell_node
                            && (ce.tag == "th" || ce.tag == "td")
                        {
                            let header = ce.tag == "th";
                            let align = ce.attrs.get("align").and_then(|a| {
                                match a.to_ascii_lowercase().as_str() {
                                    "center" => Some(HAlign::Center),
                                    "right" => Some(HAlign::Right),
                                    "left" => Some(HAlign::Left),
                                    _ => None,
                                }
                            });
                            let spans: Vec<RichSpan> =
                                extract_rich_paragraphs(&ce.children).into_iter().flatten().collect();
                            row.push(TableCell {
                                spans,
                                header,
                                align,
                            });
                        }
                    }
                    if !row.is_empty() {
                        out.push(row);
                    }
                }
                _ => {}
            }
        }
    }
}

fn lower_children(nodes: &[DomNode]) -> Result<Vec<Node>, ParseError> {
    let mut out = Vec::new();
    for n in nodes {
        if let Some(ir) = lower_node(n)? {
            out.push(ir);
        }
    }
    Ok(out)
}

fn build_ir_node(el: &Element, tag: &str, kind: NodeKind) -> Node {
    let id = el.attrs.get("id").cloned();
    let classes = el
        .attrs
        .get("class")
        .map(|s| s.split_whitespace().map(String::from).collect())
        .unwrap_or_default();
    let inline_style = el
        .attrs
        .get("style")
        .map(|s| parse_declarations(s))
        .unwrap_or_default();

    let animate = el.attrs.get("animate").and_then(|a| {
        let kind = match a.trim().to_ascii_lowercase().as_str() {
            "appear" => AnimationKind::Appear,
            "fade" => AnimationKind::Fade,
            "fly-in" | "fly_in" | "fly" => AnimationKind::FlyIn,
            "wipe" => AnimationKind::Wipe,
            _ => return None,
        };
        let order = el
            .attrs
            .get("animate-order")
            .and_then(|o| o.parse::<u32>().ok());
        let duration_ms = el
            .attrs
            .get("animate-duration")
            .and_then(|d| d.trim_end_matches("ms").parse::<u32>().ok())
            .unwrap_or(400);
        Some(Animation {
            kind,
            order,
            duration_ms,
        })
    });

    let grouped = el
        .attrs
        .get("group")
        .is_some_and(|v| v.is_empty() || !v.eq_ignore_ascii_case("false"));

    let mut attrs = el.attrs.clone();
    attrs.remove("id");
    attrs.remove("class");
    attrs.remove("style");
    attrs.remove("group");
    attrs.remove("animate");
    attrs.remove("animate-order");
    attrs.remove("animate-duration");
    attrs.remove("transition");
    attrs.remove("transition-duration");

    Node {
        tag: tag.to_string(),
        id,
        classes,
        inline_style,
        attrs,
        grouped,
        animate,
        span: Some(el.span),
        kind,
    }
}

fn parse_grid_columns(raw: Option<&str>) -> Vec<f32> {
    let Some(s) = raw else {
        return vec![1.0, 1.0];
    };
    let trimmed = s.trim();
    if let Ok(count) = trimmed.parse::<usize>() {
        return vec![1.0; count.max(1)];
    }
    let parts: Vec<f32> = trimmed
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.trim_end_matches("fr").parse::<f32>().ok())
        .collect();
    if parts.is_empty() {
        vec![1.0, 1.0]
    } else {
        parts
    }
}

fn extract_bullet_items(nodes: &[DomNode]) -> Vec<BulletItem> {
    let mut items = Vec::new();
    for node in nodes {
        if let DomNode::Element(el) = node
            && el.tag == "li"
        {
            let mut spans = Vec::new();
            let mut children = Vec::new();
            for child in &el.children {
                match child {
                    DomNode::Element(sub) if sub.tag == "ul" || sub.tag == "ol" => {
                        children.extend(extract_bullet_items(&sub.children));
                    }
                    _ => {
                        let mut p = vec![Vec::new()];
                        collect_inline_spans(child, InlineCtx::default(), &mut p);
                        for mut para in p {
                            spans.append(&mut para);
                        }
                    }
                }
            }
            trim_spans(&mut spans);
            items.push(BulletItem { spans, children });
        }
    }
    items
}

#[derive(Debug, Clone, Default)]
struct InlineCtx {
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<bool>,
    color: Option<String>,
    href: Option<String>,
    superscript: bool,
    subscript: bool,
}

fn extract_rich_paragraphs(nodes: &[DomNode]) -> Vec<Vec<RichSpan>> {
    let mut paragraphs: Vec<Vec<RichSpan>> = vec![Vec::new()];
    for node in nodes {
        collect_inline_spans(node, InlineCtx::default(), &mut paragraphs);
    }
    for p in &mut paragraphs {
        trim_spans(p);
    }
    // Remove leading/trailing empty paragraphs if multiple exist
    while paragraphs.len() > 1 && paragraphs.first().is_some_and(|p| p.is_empty()) {
        paragraphs.remove(0);
    }
    while paragraphs.len() > 1 && paragraphs.last().is_some_and(|p| p.is_empty()) {
        paragraphs.pop();
    }
    paragraphs
}

fn collect_inline_spans(node: &DomNode, ctx: InlineCtx, paragraphs: &mut Vec<Vec<RichSpan>>) {
    match node {
        DomNode::Text(raw) => {
            let collapsed = collapse_whitespace(raw);
            if collapsed.is_empty() {
                return;
            }
            paragraphs.last_mut().unwrap().push(RichSpan {
                text: collapsed,
                bold: ctx.bold,
                italic: ctx.italic,
                underline: ctx.underline,
                color: ctx.color,
                href: ctx.href,
                superscript: ctx.superscript,
                subscript: ctx.subscript,
                math: None,
                field: None,
            });
        }
        DomNode::Element(el) => {
            if el.tag == "br" {
                paragraphs.push(Vec::new());
                return;
            }
            if el.tag == "m" {
                let latex = collect_raw_text(&el.children).trim().to_string();
                if !latex.is_empty() {
                    paragraphs.last_mut().unwrap().push(RichSpan {
                        text: latex.clone(),
                        bold: ctx.bold,
                        italic: Some(true),
                        underline: ctx.underline,
                        color: ctx.color,
                        href: ctx.href,
                        superscript: false,
                        subscript: false,
                        math: Some(latex),
                        field: None,
                    });
                }
                return;
            }
            if el.tag == "slide-number" || el.tag == "slide-count" {
                let field = if el.tag == "slide-number" {
                    TextField::SlideNumber
                } else {
                    TextField::SlideCount
                };
                paragraphs.last_mut().unwrap().push(RichSpan {
                    text: "00".to_string(),
                    bold: ctx.bold,
                    italic: ctx.italic,
                    underline: ctx.underline,
                    color: ctx.color,
                    href: ctx.href,
                    superscript: ctx.superscript,
                    subscript: ctx.subscript,
                    math: None,
                    field: Some(field),
                });
                return;
            }
            let mut next = ctx;
            match el.tag.as_str() {
                "b" | "strong" => next.bold = Some(true),
                "i" | "em" => next.italic = Some(true),
                "u" => next.underline = Some(true),
                "sup" => next.superscript = true,
                "sub" => next.subscript = true,
                "a" => {
                    if let Some(href) = el.attrs.get("href") {
                        next.href = Some(href.clone());
                    }
                    next.underline = Some(true);
                }
                _ => {}
            }
            if let Some(c) = el.attrs.get("color") {
                next.color = Some(c.clone());
            } else if let Some(style) = el.attrs.get("style") {
                for decl in parse_declarations(style) {
                    if decl.name == "color" {
                        next.color = Some(decl.value);
                    }
                }
            }
            for child in &el.children {
                collect_inline_spans(child, next.clone(), paragraphs);
            }
        }
    }
}

fn collapse_whitespace(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_ws = false;
    for ch in raw.chars() {
        if ch.is_whitespace() {
            if !prev_ws {
                out.push(' ');
                prev_ws = true;
            }
        } else {
            out.push(ch);
            prev_ws = false;
        }
    }
    out
}

fn trim_spans(spans: &mut Vec<RichSpan>) {
    if let Some(first) = spans.first_mut() {
        first.text = first.text.trim_start().to_string();
    }
    if let Some(last) = spans.last_mut() {
        last.text = last.text.trim_end().to_string();
    }
    spans.retain(|s| !s.text.is_empty());
}

fn collect_raw_text(nodes: &[DomNode]) -> String {
    let mut out = String::new();
    for n in nodes {
        if let DomNode::Text(t) = n {
            out.push_str(t);
        }
    }
    out
}

fn collect_plain_text(nodes: &[DomNode]) -> String {
    let mut out = String::new();
    for n in nodes {
        match n {
            DomNode::Text(t) => out.push_str(t),
            DomNode::Element(el) => out.push_str(&collect_plain_text(&el.children)),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Lenient HTML/Slide Tokenizer & Recursive-Descent Parser
// ---------------------------------------------------------------------------

struct HtmlParser<'a> {
    src: &'a str,
    pos: usize,
    line: usize,
    col: usize,
}

impl<'a> HtmlParser<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            pos: 0,
            line: 1,
            col: 1,
        }
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.src.len()
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        if ch == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(ch)
    }

    fn starts_with(&self, s: &str) -> bool {
        self.rest().starts_with(s)
    }

    fn starts_with_ignore_ascii_case(&self, s: &str) -> bool {
        self.rest()
            .get(..s.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(s))
    }

    fn skip_ws(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_whitespace() {
                self.bump();
            } else {
                break;
            }
        }
    }

    fn parse_nodes(&mut self, stop_tag: Option<&str>) -> Result<Vec<DomNode>, ParseError> {
        let mut nodes = Vec::new();
        while !self.is_eof() {
            if self.starts_with("<!--") {
                self.skip_comment();
                continue;
            }
            if self.starts_with_ignore_ascii_case("<!doctype") {
                self.skip_until('>');
                continue;
            }
            if self.starts_with("</") {
                let save_pos = self.pos;
                let save_line = self.line;
                let save_col = self.col;
                self.bump(); // <
                self.bump(); // /
                self.skip_ws();
                let close_name = self.read_ident().to_ascii_lowercase();
                self.skip_until('>');
                if stop_tag.is_some_and(|t| t == close_name) {
                    return Ok(nodes);
                }
                // Unmatched closing tag: if we have a stop_tag, restore so parent can match, else ignore
                if stop_tag.is_some() {
                    self.pos = save_pos;
                    self.line = save_line;
                    self.col = save_col;
                    return Ok(nodes);
                }
                continue;
            }
            if self.starts_with("<") {
                let el = self.parse_element()?;
                nodes.push(DomNode::Element(el));
            } else {
                let text = self.read_text();
                if !text.is_empty() {
                    nodes.push(DomNode::Text(decode_entities(&text)));
                }
            }
        }
        Ok(nodes)
    }

    fn parse_element(&mut self) -> Result<Element, ParseError> {
        let span = SourceSpan {
            line: self.line,
            col: self.col,
        };
        self.bump(); // '<'
        let tag = self.read_ident().to_ascii_lowercase();
        if tag.is_empty() {
            return Err(ParseError::Html {
                line: span.line,
                col: span.col,
                message: "expected tag name after '<'".to_string(),
            });
        }

        let mut attrs = HashMap::new();
        let mut self_closing = false;

        loop {
            self.skip_ws();
            if self.is_eof() {
                break;
            }
            if self.starts_with("/>") {
                self.bump();
                self.bump();
                self_closing = true;
                break;
            }
            if self.starts_with(">") {
                self.bump();
                break;
            }
            let name = self.read_attr_name().to_ascii_lowercase();
            if name.is_empty() {
                self.bump();
                continue;
            }
            self.skip_ws();
            let value = if self.starts_with("=") {
                self.bump();
                self.skip_ws();
                decode_entities(&self.read_attr_value())
            } else {
                String::new()
            };
            attrs.insert(name, value);
        }

        if self_closing || VOID_TAGS.contains(&tag.as_str()) {
            return Ok(Element {
                tag,
                attrs,
                children: Vec::new(),
                span,
            });
        }

        // Raw-text elements (<style>, <script>, <math>, <m>)
        if tag == "style" || tag == "script" || tag == "math" || tag == "m" {
            let raw = self.read_raw_until_close(&tag);
            return Ok(Element {
                tag,
                attrs,
                children: vec![DomNode::Text(raw)],
                span,
            });
        }

        let children = self.parse_nodes(Some(&tag))?;
        Ok(Element {
            tag,
            attrs,
            children,
            span,
        })
    }

    fn read_raw_until_close(&mut self, tag: &str) -> String {
        let start = self.pos;
        let close_needle = format!("</{}", tag);
        while !self.is_eof() {
            if self.starts_with_ignore_ascii_case(&close_needle) {
                let end = self.pos;
                self.skip_until('>');
                return self.src[start..end].to_string();
            }
            self.bump();
        }
        self.src[start..].to_string()
    }

    fn read_ident(&mut self) -> String {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ':' {
                self.bump();
            } else {
                break;
            }
        }
        self.src[start..self.pos].to_string()
    }

    fn read_attr_name(&mut self) -> String {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if !c.is_whitespace() && c != '=' && c != '>' && c != '/' {
                self.bump();
            } else {
                break;
            }
        }
        self.src[start..self.pos].to_string()
    }

    fn read_attr_value(&mut self) -> String {
        if let Some(quote @ ('"' | '\'')) = self.peek() {
            self.bump();
            let start = self.pos;
            while let Some(c) = self.peek() {
                if c == quote {
                    let end = self.pos;
                    self.bump();
                    return self.src[start..end].to_string();
                }
                self.bump();
            }
            self.src[start..self.pos].to_string()
        } else {
            let start = self.pos;
            while let Some(c) = self.peek() {
                if !c.is_whitespace() && c != '>' && c != '/' {
                    self.bump();
                } else {
                    break;
                }
            }
            self.src[start..self.pos].to_string()
        }
    }

    fn read_text(&mut self) -> String {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c == '<' {
                break;
            }
            self.bump();
        }
        self.src[start..self.pos].to_string()
    }

    fn skip_comment(&mut self) {
        for _ in 0..4 {
            self.bump();
        }
        while !self.is_eof() {
            if self.starts_with("-->") {
                for _ in 0..3 {
                    self.bump();
                }
                return;
            }
            self.bump();
        }
    }

    fn skip_until(&mut self, target: char) {
        while let Some(c) = self.bump() {
            if c == target {
                return;
            }
        }
    }
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
        .replace("&mdash;", "—")
        .replace("&ndash;", "–")
        .replace("&ge;", "≥")
        .replace("&le;", "≤")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_deck_with_style_and_slide() {
        let html = r#"
        <!doctype html>
        <deck title="Demo" theme="plex" size="16:9">
          <style>
            :root { --accent: #0F62FE; }
            .title { font-size: 36pt; color: var(--accent); }
          </style>
          <slide name="Intro">
            <row gap="16pt">
              <h1 class="title">Hello <b>World</b></h1>
              <spacer />
              <p>Right side</p>
            </row>
            <notes>Speaker notes here</notes>
          </slide>
        </deck>
        "#;
        let deck = parse_deck(html, None).unwrap();
        assert_eq!(deck.title.as_deref(), Some("Demo"));
        assert_eq!(deck.theme, "plex");
        assert_eq!(deck.stylesheets.len(), 1);
        assert_eq!(deck.slides.len(), 1);
        assert_eq!(deck.slides[0].notes.as_deref(), Some("Speaker notes here"));
        let row = &deck.slides[0].root.children()[0];
        assert_eq!(row.tag, "row");
        assert_eq!(row.children().len(), 3);
    }

    #[test]
    fn parses_raw_math_and_deck_footer_opt_out() {
        let html = r#"
        <deck title="Math & Footer">
          <footer><p>Slide <slide-number /> / <slide-count /></p></footer>
          <slide name="Cover" no-footer>
            <h1>Cover</h1>
          </slide>
          <slide name="Eq">
            <math>x < y \le z</math>
            <p>Inline <m>\alpha < 1</m> test</p>
          </slide>
        </deck>
        "#;
        let deck = parse_deck(html, None).unwrap();
        assert_eq!(deck.slides.len(), 2);
        // Cover opted out of footer: only <h1>
        assert_eq!(deck.slides[0].root.children().len(), 1);
        // Eq has <math>, <p>, and injected <footer>
        let eq_children = deck.slides[1].root.children();
        assert_eq!(eq_children.len(), 3);
        match &eq_children[0].kind {
            NodeKind::Math { latex } => assert_eq!(latex, r"x < y \le z"),
            other => panic!("expected Math, got {other:?}"),
        }
        match &eq_children[1].kind {
            NodeKind::Text { paragraphs, .. } => {
                assert!(paragraphs[0].iter().any(|s| s.math.as_deref() == Some(r"\alpha < 1")));
            }
            other => panic!("expected Text, got {other:?}"),
        }
        assert_eq!(eq_children[2].tag, "p");
        match &eq_children[2].kind {
            NodeKind::Text { paragraphs, .. } => {
                assert!(paragraphs[0].iter().any(|s| s.field == Some(TextField::SlideNumber)));
                assert!(paragraphs[0].iter().any(|s| s.field == Some(TextField::SlideCount)));
            }
            other => panic!("expected footer Text, got {other:?}"),
        }
    }
}
