//! Versioned source and document compilation. See the results example for owned authoring.
//! Use a session for static projects and the native feature for explicit host files.
#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
pub mod native;
pub use diag::{Diagnostic, Severity};
pub use session::{CompiledPresentation, Request as SourceProject, Session as CompileContext};

/// Supported version of stable authored intent.
pub const SCHEMA_VERSION: u32 = 1;
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub const CAPABILITIES: &[&str] = &[
    "pptx",
    "svg",
    "layout",
    "lint",
    "virtual-assets",
    "static-source",
    "document",
    "structured-chart-data",
    "rich-document",
];
pub fn capabilities() -> &'static [&'static str] {
    CAPABILITIES
}
pub fn build_info() -> String {
    serde_json::json!({"engine":version(),"schemaVersion":SCHEMA_VERSION,"capabilities":capabilities(),"security":"untrusted","scripts":false,"filesystem":false,"fonts":"bundled"}).to_string()
}

#[derive(Clone, Copy, Default)]
pub struct CompileSettings {
    pub strict: bool,
}

pub fn compile_source<'a>(
    context: &'a mut CompileContext,
    project: &SourceProject,
    options: CompileSettings,
) -> Result<CompiledPresentation<'a>, Vec<Diagnostic>> {
    context.prepare(project, options.strict)
}
pub fn compile_document<'a>(
    context: &'a mut CompileContext,
    document: &Presentation,
    options: CompileSettings,
) -> Result<CompiledPresentation<'a>, Vec<Diagnostic>> {
    document.compile(context, options.strict)
}

pub mod contract;
pub mod diag;
pub mod edit;
pub mod session;
use serde::{Deserialize, Serialize};
use session::{Request, Session};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Presentation {
    pub version: u32,
    pub title: String,
    #[serde(default)]
    pub size: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub theme: Option<String>,
    #[serde(default)]
    pub template: Option<String>,
    #[serde(default)]
    pub stylesheet: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition_duration: Option<String>,
    pub slides: Vec<Slide>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slide {
    pub id: String,
    #[serde(default)]
    pub fade: bool,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub layout: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition_duration: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition_dir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advance_on_click: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advance_after: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attrs: BTreeMap<String, String>,
    pub children: Vec<Element>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    H1,
    H2,
    H3,
    H4,
    H5,
    H6,
    P,
    Span,
    Text,
    B,
    Strong,
    I,
    Em,
    U,
    S,
    Code,
    A,
    Br,
    Sup,
    Sub,
    Mark,
    Row,
    Column,
    Grid,
    Stack,
    Card,
    Box,
    Shape,
    Img,
    Ul,
    Ol,
    Li,
    Table,
    Thead,
    Tbody,
    Tr,
    Th,
    Td,
    Chart,
    Series,
    Axis,
    Legend,
    Datalabels,
    #[serde(rename = "ref-line")]
    RefLine,
    Divider,
    Spacer,
    Codeblock,
    Math,
    Svg,
    Icon,
    Smartart,
    Diagram,
    Connector,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Element {
    pub kind: Kind,
    pub id: String,
    #[serde(default)]
    pub attrs: BTreeMap<String, String>,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub children: Vec<Element>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chart_data: Option<ChartData>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChartData {
    pub categories: Vec<String>,
    pub series: Vec<ChartSeries>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChartSeries {
    pub name: String,
    pub values: Vec<f64>,
}

use presentlib_ir::{ExpandedNode, SourceSpan, normalize_asset_path};

fn element(
    tag: &str,
    attrs: impl IntoIterator<Item = (String, String)>,
    child_count: usize,
) -> ExpandedNode {
    ExpandedNode::Element {
        tag: tag.to_owned(),
        attrs: attrs.into_iter().collect(),
        child_count,
        span: SourceSpan::default(),
        source_file: None,
    }
}

fn register<'a>(ids: &mut BTreeSet<&'a str>, id: &'a str) -> Result<(), String> {
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        || !ids.insert(id)
    {
        return Err(format!("Invalid or duplicate ID: {id}"));
    }
    Ok(())
}

pub(crate) const BASE_V1_ATTRS: &[&str] = &[
    "flex",
    "categories",
    "fill",
    "gap",
    "padding",
    "width",
    "height",
    "align",
    "color",
    "font-size",
    "font-weight",
    "background",
    "src",
    "kind",
    "values",
    "name",
    "animate",
    "columns",
    "position",
    "left",
    "fit",
    "crop",
    "radius",
    "placeholder",
    "font-family",
    "top",
];

const RICH_ATTRS: &[&str] = &[
    "class",
    "style",
    "href",
    "target",
    "colspan",
    "rowspan",
    "lang",
    "line-numbers",
    "highlight",
    "title",
    "code-theme",
    "size",
    "layout",
    "provider",
    "from",
    "to",
    "from-anchor",
    "to-anchor",
    "routing",
    "arrow",
    "dashed",
    "label",
    "x1",
    "y1",
    "x2",
    "y2",
    "stroke",
    "stroke-width",
    "shape",
    "orientation",
    "thickness",
    "animate-order",
    "animate-duration",
    "animate-trigger",
    "animate-delay",
    "animate-dir",
    "alt",
    "legend",
    "data-labels",
    "stacked",
    "horizontal",
    "y-min",
    "y-max",
    "format",
    "color-scheme",
    "viewbox",
    "d",
    "start",
    "type",
    "marker",
    "smartart",
];

const ALLOWED_SLIDE_ATTRS: &[&str] = &["class", "style", "background", "padding", "gap"];

const ALLOWED_ANIMATE: &[&str] = &[
    "appear",
    "fade",
    "fly-in",
    "wipe",
    "zoom",
    "float-in",
    "split",
    "fade-out",
    "fly-out",
    "blinds-in",
    "disappear",
    "pulse",
    "grow",
];

pub(crate) const BASE_V1_ANIMATE: &[&str] = &["fade", "appear", "fly-in", "wipe"];

fn is_allowed_attr(key: &str) -> bool {
    BASE_V1_ATTRS.contains(&key) || RICH_ATTRS.contains(&key)
}

fn validate_static_text(value: &str, label: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err(format!("Empty {label}"));
    }
    if value.contains("{{") || value.contains("{%") || value.chars().any(char::is_control) {
        return Err(format!("Invalid {label}"));
    }
    Ok(())
}

fn validate_style_value(value: &str, owner: &str) -> Result<(), String> {
    let lower = value.to_ascii_lowercase();
    if let Some(pos) = lower.find("url(") {
        let rest = lower[pos + 4..]
            .trim_start()
            .trim_start_matches(['\'', '"']);
        if ["http:", "https:", "file:", "data:"]
            .iter()
            .any(|scheme| rest.starts_with(scheme))
        {
            return Err(format!("Disallowed url() scheme in style on {owner}"));
        }
    }
    Ok(())
}

fn validate_length_attr(key: &str, value: &str, owner: &str) -> Result<(), String> {
    for part in value.split_whitespace() {
        let raw = ["pt", "px", "%", "in", "cm", "mm", "em"]
            .iter()
            .find_map(|unit| part.strip_suffix(unit))
            .unwrap_or(part);
        if !raw
            .parse::<f64>()
            .is_ok_and(|n| n.is_finite() && n.abs() <= 1_000_000.0)
        {
            return Err(format!("Invalid {key} on {owner}"));
        }
    }
    Ok(())
}

fn validate_attr(key: &str, value: &str, owner: &str) -> Result<(), String> {
    if !is_allowed_attr(key) {
        return Err(format!("Unsupported attribute: {key}"));
    }
    validate_static_text(value, &format!("{key} on {owner}"))?;
    if key == "style" {
        validate_style_value(value, owner)?;
    }
    if key == "animate" && !ALLOWED_ANIMATE.contains(&value) {
        return Err(format!("Unsupported animation on {owner}"));
    }
    if matches!(
        key,
        "width" | "height" | "font-size" | "gap" | "padding" | "top" | "left" | "flex"
    ) {
        validate_length_attr(key, value, owner)?;
    }
    if key == "columns" && !value.parse::<u16>().is_ok_and(|n| (1..=256).contains(&n)) {
        return Err(format!("Invalid grid columns on {owner}"));
    }
    if key == "position" && !matches!(value, "absolute" | "relative" | "static") {
        return Err(format!("Invalid positioning on {owner}"));
    }
    if key == "values"
        && value
            .split(',')
            .any(|n| !n.trim().parse::<f64>().is_ok_and(f64::is_finite))
    {
        return Err(format!("Invalid chart values on {owner}"));
    }
    if key == "src"
        && (normalize_asset_path(value).as_deref() != Some(value)
            || value.contains(':')
            || value.starts_with(['/', '\\']))
    {
        return Err(format!("Expected a virtual asset path on {owner}"));
    }
    Ok(())
}

fn row_column_count(row: &Element, owner: &str) -> Result<usize, String> {
    if row.kind != Kind::Tr || row.children.is_empty() {
        return Err(format!("Expected rectangular table on {owner}"));
    }
    let mut total = 0usize;
    for cell in &row.children {
        if !matches!(cell.kind, Kind::Td | Kind::Th) {
            return Err(format!("Expected rectangular table on {owner}"));
        }
        let span = match cell.attrs.get("colspan") {
            Some(raw) => raw
                .parse::<usize>()
                .ok()
                .filter(|&n| (1..=256).contains(&n))
                .ok_or_else(|| format!("Invalid colspan on {}", cell.id))?,
            None => 1,
        };
        total = total.saturating_add(span);
    }
    Ok(total)
}

fn validate_table(element: &Element) -> Result<(), String> {
    let mut rows: Vec<&Element> = Vec::new();
    for child in &element.children {
        match child.kind {
            Kind::Tr => rows.push(child),
            Kind::Thead | Kind::Tbody => {
                if child.children.is_empty() {
                    return Err(format!("Expected rectangular table on {}", element.id));
                }
                for nested in &child.children {
                    if nested.kind != Kind::Tr {
                        return Err(format!("Expected rectangular table on {}", element.id));
                    }
                    rows.push(nested);
                }
            }
            _ => return Err(format!("Expected rectangular table on {}", element.id)),
        }
    }
    let Some((first, rest)) = rows.split_first() else {
        return Err(format!("Expected rectangular table on {}", element.id));
    };
    let expected = row_column_count(first, &element.id)?;
    if expected == 0 {
        return Err(format!("Expected rectangular table on {}", element.id));
    }
    for row in rest {
        if row_column_count(row, &element.id)? != expected {
            return Err(format!("Expected rectangular table on {}", element.id));
        }
    }
    Ok(())
}

fn validate_chart(element: &Element) -> Result<(), String> {
    if let Some(data) = &element.chart_data {
        if !matches!(element.kind, Kind::Chart)
            || !element.children.is_empty()
            || element.attrs.contains_key("categories")
            || element.attrs.contains_key("values")
            || !element.text.is_empty()
        {
            return Err(format!(
                "Structured chart data cannot be combined with legacy data on {}",
                element.id
            ));
        }
        if !element.attrs.get("kind").is_some_and(|kind| {
            ["column", "bar", "line", "area", "pie", "doughnut", "radar"].contains(&kind.as_str())
                && (!matches!(kind.as_str(), "pie" | "doughnut") || data.series.len() == 1)
        }) {
            return Err(format!(
                "Unsupported structured chart kind or series count on {}",
                element.id
            ));
        }
        return data.validate();
    }
    if matches!(element.kind, Kind::Chart) {
        let categories = element
            .attrs
            .get("categories")
            .ok_or("Expected chart categories")?;
        let count = categories.split(',').count();
        let series_children: Vec<&Element> = element
            .children
            .iter()
            .filter(|child| {
                !matches!(
                    child.kind,
                    Kind::Axis | Kind::Legend | Kind::Datalabels | Kind::RefLine
                )
            })
            .collect();
        if series_children.is_empty()
            || categories.split(',').any(|x| x.trim().is_empty())
            || series_children.iter().any(|child| {
                child.kind != Kind::Series
                    || child
                        .attrs
                        .get("values")
                        .is_none_or(|v| v.split(',').count() != count)
            })
        {
            return Err(format!("Expected one value per category on {}", element.id));
        }
    }
    Ok(())
}

impl Element {
    fn write<'a>(
        &'a self,
        out: &mut Vec<ExpandedNode>,
        ids: &mut BTreeSet<&'a str>,
        depth: usize,
    ) -> Result<(), String> {
        if depth > 48 || ids.len() >= session::MAX_NODES {
            return Err("Document complexity limit exceeded".into());
        }
        register(ids, &self.id)?;
        if self.kind == Kind::Text {
            if !self.children.is_empty() || !self.attrs.is_empty() {
                return Err(format!(
                    "Text run {} cannot have children or attributes",
                    self.id
                ));
            }
            out.push(ExpandedNode::Text(self.text.clone()));
            return Ok(());
        }
        let tag = serde_json::to_value(self.kind).map_err(|e| e.to_string())?;
        let tag = tag.as_str().ok_or("Invalid element")?;
        if self.kind == Kind::Img && !self.attrs.contains_key("src") {
            return Err(format!("Missing source on {}", self.id));
        }
        validate_chart(self)?;
        if self.kind == Kind::Table {
            validate_table(self)?;
        }
        for (key, value) in &self.attrs {
            validate_attr(key, value, &self.id)?;
        }
        if !self.text.is_empty() {
            out.push(ExpandedNode::Text(self.text.clone()));
        }
        for child in &self.children {
            child.write(out, ids, depth + 1)?;
        }
        let mut attrs = self.attrs.clone();
        attrs.insert("id".into(), self.id.clone());
        if let Some(data) = &self.chart_data {
            attrs.insert(
                "categories".into(),
                data.categories
                    .iter()
                    .map(|label| format!("\"{}\"", label.replace('"', "\"\"")))
                    .collect::<Vec<_>>()
                    .join(","),
            );
            for series in &data.series {
                out.push(element(
                    "series",
                    [
                        ("name".into(), series.name.clone()),
                        (
                            "values".into(),
                            series
                                .values
                                .iter()
                                .map(f64::to_string)
                                .collect::<Vec<_>>()
                                .join(","),
                        ),
                    ],
                    0,
                ));
            }
            out.push(element(tag, attrs, data.series.len()));
            return Ok(());
        }
        out.push(element(
            tag,
            attrs,
            self.children.len() + usize::from(!self.text.is_empty()),
        ));
        Ok(())
    }
}

impl ChartData {
    fn validate(&self) -> Result<(), String> {
        let valid_label =
            |label: &str| !label.trim().is_empty() && !label.chars().any(char::is_control);
        if self.categories.is_empty()
            || self.categories.len() > 10_000
            || self.categories.iter().any(|label| !valid_label(label))
            || self.series.is_empty()
            || self.series.len() > 256
        {
            return Err("Expected 1–10000 category labels and 1–256 chart series".into());
        }
        for (index, series) in self.series.iter().enumerate() {
            if !valid_label(&series.name)
                || series.values.len() != self.categories.len()
                || series.values.iter().any(|value| !value.is_finite())
            {
                return Err(format!(
                    "Invalid chart series at index {index}: expected a name and one finite value per category"
                ));
            }
        }
        Ok(())
    }
}

impl Presentation {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            version: 1,
            title: title.into(),
            size: None,
            author: None,
            theme: None,
            template: None,
            stylesheet: String::new(),
            transition: None,
            transition_duration: None,
            slides: vec![],
        }
    }

    /// Validate and freeze an independently owned document. Compilation still checks session assets.
    pub fn snapshot(&self) -> Result<FrozenDocument, String> {
        self.nodes()?;
        Ok(FrozenDocument(self.clone()))
    }

    pub fn slide_mut(&mut self, id: &str) -> Option<&mut Slide> {
        self.slides.iter_mut().find(|s| s.id == id)
    }

    pub fn move_slide(&mut self, id: &str, index: usize) -> Result<(), String> {
        if index >= self.slides.len() {
            return Err("Slide index out of range".into());
        }
        let from = self
            .slides
            .iter()
            .position(|slide| slide.id == id)
            .ok_or("Unknown slide")?;
        let slide = self.slides.remove(from);
        self.slides.insert(index, slide);
        Ok(())
    }

    pub fn add_slide(&mut self, id: impl Into<String>) -> &mut Slide {
        self.slides.push(Slide {
            id: id.into(),
            fade: false,
            notes: String::new(),
            layout: None,
            transition: None,
            transition_duration: None,
            transition_dir: None,
            advance_on_click: None,
            advance_after: None,
            attrs: BTreeMap::new(),
            children: vec![],
        });
        self.slides.last_mut().expect("just inserted")
    }

    fn nodes(&self) -> Result<Vec<ExpandedNode>, String> {
        if self.version != 1 || self.slides.is_empty() || self.slides.len() > session::MAX_SLIDES {
            return Err("Expected version 1 and 1 to 200 slides".into());
        }
        // Check nesting before recursive serialization, including typed builders.
        let mut pending: Vec<_> = self
            .slides
            .iter()
            .map(|slide| (slide.children.as_slice(), 1))
            .collect();
        let mut count = 0;
        while let Some((children, depth)) = pending.pop() {
            count += children.len();
            if depth > 48 || count > session::MAX_NODES {
                return Err("Document complexity limit exceeded".into());
            }
            pending.extend(
                children
                    .iter()
                    .filter(|child| !child.children.is_empty())
                    .map(|child| (child.children.as_slice(), depth + 1)),
            );
        }
        if serde_json::to_vec(self).map_err(|e| e.to_string())?.len() > session::MAX_SOURCE_BYTES {
            return Err("Document exceeds source limit".into());
        }
        let mut ids = BTreeSet::new();
        let mut nodes = Vec::new();
        if self.stylesheet.contains("{{") || self.stylesheet.contains("{%") {
            return Err("Use static CSS in document stylesheets".into());
        }
        if !self.stylesheet.is_empty() {
            nodes.push(ExpandedNode::Text(self.stylesheet.clone()));
            nodes.push(element("style", [], 1));
        }
        for slide in &self.slides {
            register(&mut ids, &slide.id)?;
            for node in &slide.children {
                node.write(&mut nodes, &mut ids, 1)?;
            }
            if !slide.notes.is_empty() {
                nodes.push(ExpandedNode::Text(slide.notes.clone()));
                nodes.push(element("notes", [], 1));
            }
            let mut attrs = BTreeMap::from([
                ("id".into(), slide.id.clone()),
                ("name".into(), slide.id.clone()),
            ]);
            if let Some(layout) = &slide.layout {
                if self.template.is_none() || layout.trim().is_empty() {
                    return Err("Slide layouts require a template and a layout name".into());
                }
                attrs.insert("layout".into(), layout.clone());
            }
            if slide.fade && slide.transition.is_some() {
                return Err(format!(
                    "Slide {} cannot set both fade and transition",
                    slide.id
                ));
            }
            if slide.fade {
                attrs.insert("transition".into(), "fade".into());
            } else if let Some(transition) = &slide.transition {
                validate_static_text(transition, &format!("transition on {}", slide.id))?;
                attrs.insert("transition".into(), transition.clone());
            }
            if let Some(duration) = &slide.transition_duration {
                validate_static_text(duration, &format!("transition-duration on {}", slide.id))?;
                attrs.insert("transition-duration".into(), duration.clone());
            }
            if let Some(direction) = &slide.transition_dir {
                validate_static_text(direction, &format!("transition-dir on {}", slide.id))?;
                attrs.insert("transition-dir".into(), direction.clone());
            }
            if let Some(on_click) = slide.advance_on_click {
                attrs.insert("advance-on-click".into(), on_click.to_string());
            }
            if let Some(after) = &slide.advance_after {
                validate_static_text(after, &format!("advance-after on {}", slide.id))?;
                attrs.insert("advance-after".into(), after.clone());
            }
            for (key, value) in &slide.attrs {
                if !ALLOWED_SLIDE_ATTRS.contains(&key.as_str()) {
                    return Err(format!("Unsupported slide attribute: {key}"));
                }
                validate_static_text(value, &format!("{key} on {}", slide.id))?;
                if key == "style" {
                    validate_style_value(value, &slide.id)?;
                }
                if matches!(key.as_str(), "padding" | "gap") {
                    validate_length_attr(key, value, &slide.id)?;
                }
                attrs.insert(key.clone(), value.clone());
            }
            nodes.push(element(
                "slide",
                attrs,
                slide.children.len() + usize::from(!slide.notes.is_empty()),
            ));
        }
        let size = self.size.as_deref().unwrap_or("16:9");
        if presentlib_ir::SlideSize::try_parse(size).is_none() {
            return Err("Invalid slide size".into());
        }
        let mut attrs = BTreeMap::from([
            ("size".into(), size.into()),
            ("title".into(), self.title.clone()),
        ]);
        if let Some(author) = &self.author {
            attrs.insert("author".into(), author.clone());
        }
        if let Some(theme) = &self.theme {
            if theme.trim().is_empty() {
                return Err("Empty theme".into());
            }
            attrs.insert("theme".into(), theme.clone());
        }
        if let Some(template) = &self.template {
            if normalize_asset_path(template).as_ref() != Some(template) || template.contains(':') {
                return Err("Expected a virtual template path".into());
            }
            attrs.insert("template".into(), template.clone());
            attrs.insert("bind".into(), "auto".into());
            attrs.insert("footers".into(), "template".into());
        }
        if let Some(transition) = &self.transition {
            validate_static_text(transition, "deck transition")?;
            attrs.insert("transition".into(), transition.clone());
        }
        if let Some(duration) = &self.transition_duration {
            validate_static_text(duration, "deck transition-duration")?;
            attrs.insert("transition-duration".into(), duration.clone());
        }
        nodes.push(element(
            "deck",
            attrs,
            self.slides.len() + usize::from(!self.stylesheet.is_empty()),
        ));
        Ok(nodes)
    }
}

pub fn document_request(json: &str) -> Result<Presentation, String> {
    if json.len() > session::MAX_SOURCE_BYTES {
        return Err("Document exceeds source limit".into());
    }
    serde_json::from_str(json).map_err(|e| e.to_string())
}

pub fn build_document(json: &str) -> Result<Vec<u8>, String> {
    render_document(&mut Session::new(None), json, false).map_err(diagnostic_json)
}

pub fn render_document(
    session: &mut Session,
    json: &str,
    strict: bool,
) -> Result<Vec<u8>, Vec<Diagnostic>> {
    let deck =
        document_request(json).map_err(|e| vec![Diagnostic::error("invalid-document", e)])?;
    deck.compile(session, strict)?.pptx_bytes()
}

#[test]
fn editable_document() {
    let source = include_str!("../../../examples/sdk/results.json");
    assert!(build_document(source).unwrap().starts_with(b"PK"));
    assert!(build_document(&source.replace("margin", "revenue")).is_err());
}

#[test]
fn shared_layout_exports() {
    let request = document_request(include_str!("../../../examples/sdk/results.json")).unwrap();
    let mut session = Session::new(None);
    let mut prepared = request.compile(&mut session, false).unwrap();
    assert_eq!(prepared.svgs().unwrap().len(), 2);
    let bytes = prepared.pptx_bytes().unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let xml = std::io::read_to_string(archive.by_name("ppt/slides/slide1.xml").unwrap()).unwrap();
    assert!(xml.contains("Revenue grew") && xml.contains("<p:transition"));
    let second =
        std::io::read_to_string(archive.by_name("ppt/slides/slide2.xml").unwrap()).unwrap();
    assert!(second.contains("<a:tbl>") && second.contains("<c:chart"));
    assert!(archive.by_name("ppt/notesSlides/notesSlide1.xml").is_ok());
}

impl Element {
    /// Construct an authored table. Validation happens once during snapshot or compilation.
    pub fn table(id: String, rows: Vec<Vec<String>>) -> Self {
        let mut table = Self::new(Kind::Table, &id);
        for (i, row) in rows.into_iter().enumerate() {
            let mut tr = Self::new(Kind::Tr, format!("{id}-r{i}"));
            for (j, value) in row.into_iter().enumerate() {
                tr.add(Self::new(Kind::Td, format!("{id}-r{i}-c{j}")).text(value));
            }
            table.add(tr);
        }
        table
    }

    pub fn chart(
        id: String,
        kind: String,
        categories: Vec<String>,
        series: BTreeMap<String, Vec<f64>>,
    ) -> Result<Self, String> {
        if categories.iter().any(|s| s.contains(','))
            || !matches!(kind.as_str(), "line" | "bar" | "column")
        {
            return Err("Expected a column, bar or line chart and comma-free categories".into());
        }
        let mut chart = Self::new(Kind::Chart, &id)
            .attr("kind", kind)
            .attr("categories", categories.join(","));
        for (index, (label, values)) in series.into_iter().enumerate() {
            let values = values
                .iter()
                .map(f64::to_string)
                .collect::<Vec<_>>()
                .join(",");
            chart.add(
                Self::new(Kind::Series, format!("{id}-s{index}"))
                    .attr("name", label)
                    .attr("values", values),
            );
        }
        Ok(chart)
    }

    pub fn new(kind: Kind, id: impl Into<String>) -> Self {
        Self {
            kind,
            id: id.into(),
            attrs: BTreeMap::new(),
            text: String::new(),
            children: Vec::new(),
            chart_data: None,
        }
    }

    #[must_use]
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    #[must_use]
    pub fn attr(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.attrs.insert(name.into(), value.into());
        self
    }

    pub fn add(&mut self, child: Element) -> &mut Element {
        self.children.push(child);
        self.children.last_mut().expect("just inserted")
    }
}

impl Slide {
    pub fn add(&mut self, child: Element) -> &mut Element {
        self.children.push(child);
        self.children.last_mut().expect("just inserted")
    }
}

impl Presentation {
    pub fn compile<'a>(
        &self,
        session: &'a mut Session,
        strict: bool,
    ) -> Result<CompiledPresentation<'a>, Vec<Diagnostic>> {
        let markup = self
            .nodes()
            .map_err(|message| vec![Diagnostic::error("invalid-document", message)])?;
        let available = session.asset_paths();
        let mut missing = Vec::new();
        for node in &markup {
            if let ExpandedNode::Element { tag, attrs, .. } = node
                && tag == "img"
                && let Some(src) = attrs.get("src")
                && !available.contains(src)
            {
                let mut diagnostic =
                    Diagnostic::error("missing-asset", format!("Missing virtual image: {src}"));
                diagnostic.node_id = attrs.get("id").cloned();
                missing.push(diagnostic);
            }
        }
        if !missing.is_empty() {
            return Err(missing);
        }
        let entry = "deck.json".to_string();
        let request = Request {
            files: BTreeMap::from([(entry.clone(), String::new())]),
            entry,
            show_boxes: false,
        };
        session.prepare_input(&request, Some(markup), strict)
    }
}

pub fn parse_element(json: &str) -> Result<Element, String> {
    if json.len() > session::MAX_SOURCE_BYTES {
        return Err("Element exceeds source limit".into());
    }
    serde_json::from_str(json).map_err(|e| e.to_string())
}

pub fn parse_slide(json: &str) -> Result<Slide, String> {
    if json.len() > session::MAX_SOURCE_BYTES {
        return Err("Slide exceeds source limit".into());
    }
    serde_json::from_str(json).map_err(|error| error.to_string())
}

/// Compile a static virtual project using the same limits as the worker.
pub fn project_request(json: &str) -> Result<Request, String> {
    if json.len() > session::MAX_SOURCE_BYTES * 6 {
        return Err("Project exceeds encoded request limit".into());
    }
    serde_json::from_str(json).map_err(|error| error.to_string())
}

pub fn export_project(json: &str, strict: bool) -> Result<Vec<u8>, String> {
    let request = project_request(json)?;
    let mut session = Session::new(None);
    let mut compiled = session.prepare(&request, strict).map_err(diagnostic_json)?;
    compiled.pptx_bytes().map_err(diagnostic_json)
}

pub fn preview_project(json: &str, strict: bool) -> Result<Vec<String>, String> {
    let request = project_request(json)?;
    let mut session = Session::new(None);
    let mut compiled = session.prepare(&request, strict).map_err(diagnostic_json)?;
    compiled.svgs().map_err(diagnostic_json)
}

fn diagnostic_json(errors: Vec<Diagnostic>) -> String {
    serde_json::to_string(&errors).unwrap_or_else(|e| e.to_string())
}

pub struct FrozenDocument(Presentation);

impl FrozenDocument {
    pub fn compile<'a>(
        &self,
        context: &'a mut CompileContext,
        options: CompileSettings,
    ) -> Result<CompiledPresentation<'a>, Vec<Diagnostic>> {
        compile_document(context, &self.0, options)
    }
}

impl From<Presentation> for contract::Input {
    fn from(document: Presentation) -> Self {
        Self::Document { document }
    }
}

#[cfg(test)]
mod rich_tests {
    use super::*;

    #[test]
    fn interleaved_rich_text_and_styles_compile() {
        let mut deck = Presentation::new("Rich text");
        deck.stylesheet = ".accent { color: #17665b; }".into();
        let slide = deck.add_slide("s1");
        slide.transition = Some("fade".into());
        let mut p = Element::new(Kind::P, "p1");
        p.add(Element::new(Kind::Text, "t1").text("Grew "));
        p.add(Element::new(Kind::B, "b1").text("+24%"));
        p.add(Element::new(Kind::Text, "t2").text(" "));
        p.add(
            Element::new(Kind::Span, "sp1")
                .attr("class", "accent")
                .attr("style", "font-weight: bold")
                .text("YoY"),
        );
        slide.add(p);

        let mut session = Session::new(None);
        let mut compiled = deck.compile(&mut session, false).unwrap();
        let svgs = compiled.svgs().unwrap();
        assert_eq!(svgs.len(), 1);
        assert!(svgs[0].contains("Grew") && svgs[0].contains("+24%") && svgs[0].contains("YoY"));
        let pptx = compiled.pptx_bytes().unwrap();
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(pptx)).unwrap();
        let xml =
            std::io::read_to_string(archive.by_name("ppt/slides/slide1.xml").unwrap()).unwrap();
        assert!(xml.contains("<p:transition"));
        assert!(xml.contains("+24%") && xml.contains("b=\"1\""));
    }

    #[test]
    fn rich_elements_compile_cleanly() {
        let mut deck = Presentation::new("Technical");
        deck.transition = Some("fade".into());
        let slide = deck.add_slide("s1");
        slide.attrs.insert("padding".into(), "32pt".into());
        slide.add(Element::new(Kind::H2, "h").text("Overview"));
        let mut ul = Element::new(Kind::Ul, "list1");
        ul.add(Element::new(Kind::Li, "li1").text("First"));
        ul.add(Element::new(Kind::Li, "li2").text("Second"));
        slide.add(ul);
        let mut table = Element::new(Kind::Table, "tbl1");
        let mut thead = Element::new(Kind::Thead, "thg1");
        let mut hr = Element::new(Kind::Tr, "hr1");
        hr.add(Element::new(Kind::Th, "hc1").text("A"));
        hr.add(Element::new(Kind::Th, "hc2").text("B"));
        thead.add(hr);
        let mut tbody = Element::new(Kind::Tbody, "tbg1");
        let mut br = Element::new(Kind::Tr, "br1");
        br.add(Element::new(Kind::Td, "bc1").text("1"));
        br.add(Element::new(Kind::Td, "bc2").text("2"));
        tbody.add(br);
        table.add(thead);
        table.add(tbody);
        slide.add(table);
        slide.add(Element::new(Kind::Divider, "div1"));
        slide.add(Element::new(Kind::Spacer, "spc1"));
        let mut card = Element::new(Kind::Card, "card1");
        card.add(Element::new(Kind::Math, "m1").text("x^2 + y^2 = z^2"));
        slide.add(card);
        let mut stack = Element::new(Kind::Stack, "stk1");
        stack.add(
            Element::new(Kind::Codeblock, "cb1")
                .attr("lang", "python")
                .text("def f(x):\n    return x * 2"),
        );
        slide.add(stack);

        let mut session = Session::new(None);
        let mut compiled = deck.compile(&mut session, false).unwrap();
        let bytes = compiled.pptx_bytes().unwrap();
        assert!(bytes.starts_with(b"PK"));
    }

    #[test]
    fn wire_requires_rich_document_capability_and_rejects_fade_conflict() {
        let mut deck = Presentation::new("Gate");
        let slide = deck.add_slide("s1");
        slide.add(Element::new(Kind::Math, "m1").text("a+b=c"));
        let without_cap = serde_json::json!({
            "version": 1,
            "outputs": ["lint"],
            "input": {"type": "document", "document": deck},
        });
        let report: serde_json::Value =
            serde_json::from_str(&contract::compile_json(&without_cap.to_string())).unwrap();
        assert_eq!(report["ok"], false);

        let with_cap = serde_json::json!({
            "version": 1,
            "require": ["rich-document"],
            "outputs": ["lint"],
            "input": {"type": "document", "document": deck},
        });
        let report: serde_json::Value =
            serde_json::from_str(&contract::compile_json(&with_cap.to_string())).unwrap();
        assert_eq!(report["ok"], true, "{report}");

        let mut conflict = Presentation::new("Conflict");
        let s = conflict.add_slide("s1");
        s.fade = true;
        s.transition = Some("push".into());
        let mut session = Session::new(None);
        assert!(conflict.compile(&mut session, false).is_err());
    }
}
