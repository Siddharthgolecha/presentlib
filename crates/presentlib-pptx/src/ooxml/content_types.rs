//! `[Content_Types].xml`: default and override entries for every part in the package.

use std::collections::HashSet;

use presentlib_ir::TemplatePackage;
use presentlib_xml::El;

const NS_CONTENT_TYPES: &str = "http://schemas.openxmlformats.org/package/2006/content-types";

const CT_PRESENTATIONML: &str = "application/vnd.openxmlformats-officedocument.presentationml";
const CT_DRAWINGML: &str = "application/vnd.openxmlformats-officedocument.drawingml";

fn default_content_type(ext: &str, content_type: &str) -> El {
    El::new("Default")
        .attr("Extension", ext)
        .attr("ContentType", content_type)
}

fn override_content_type(part: String, content_type: String) -> El {
    El::new("Override")
        .attr("PartName", part)
        .attr("ContentType", content_type)
}

fn image_content_type(ext: &str) -> &'static str {
    match ext {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "glb" => presentlib_ir::model3d::CONTENT_TYPE,
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "m4a" => "audio/mp4",
        "ogg" => "audio/ogg",
        "vtt" => "text/vtt",
        _ => "application/octet-stream",
    }
}

/// Accumulates `<Default>` and `<Override>` entries, skipping duplicates.
struct ContentTypes {
    entries: Vec<El>,
    seen_defaults: HashSet<String>,
    seen_overrides: HashSet<String>,
}

impl ContentTypes {
    fn new() -> Self {
        let mut types = Self {
            entries: Vec::new(),
            seen_defaults: HashSet::new(),
            seen_overrides: HashSet::new(),
        };
        types.add_default(
            "rels",
            "application/vnd.openxmlformats-package.relationships+xml",
        );
        types.add_default("xml", "application/xml");
        types.add_default(
            "xlsx",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        );
        types
    }

    /// Register a file-extension default; extensions are case-insensitive and first one wins.
    fn add_default(&mut self, ext: &str, content_type: &str) {
        let lower = ext.to_ascii_lowercase();
        if self.seen_defaults.insert(lower.clone()) {
            self.entries
                .push(default_content_type(&lower, content_type));
        }
    }

    /// Register a per-part override; the first registration of a part wins.
    fn add_override(&mut self, part: String, content_type: String) {
        if self.seen_overrides.insert(part.clone()) {
            self.entries.push(override_content_type(part, content_type));
        }
    }

    fn into_document(self) -> String {
        El::new("Types")
            .attr("xmlns", NS_CONTENT_TYPES)
            .children(self.entries)
            .to_document()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ContentTypesParams<'a> {
    pub slide_count: usize,
    pub layout_count: usize,
    pub chart_count: usize,
    pub chartex_indices: &'a [usize],
    pub chart_drawing_indices: &'a [usize],
    pub diagram_count: usize,
    pub note_slide_nums: &'a [usize],
    pub image_exts: &'a [String],
    pub has_fonts: bool,
    pub template: Option<&'a TemplatePackage>,
}

pub fn content_types_xml(params: &ContentTypesParams<'_>) -> String {
    let mut types = ContentTypes::new();
    add_default_types(
        &mut types,
        params.image_exts,
        params.has_fonts,
        params.template,
    );
    add_fixed_overrides(&mut types);
    match params.template {
        Some(tpl) => {
            for (part, ct) in &tpl.extra_override_types {
                types.add_override(part.clone(), ct.clone());
            }
        }
        None => add_builtin_master_overrides(&mut types, params.layout_count),
    }
    add_slide_overrides(&mut types, params.slide_count, params.note_slide_nums);
    add_chart_overrides(&mut types, params.chart_count, params.chartex_indices);
    for i in params.chart_drawing_indices {
        types.add_override(
            format!("/ppt/charts/drawing{i}.xml"),
            format!("{CT_DRAWINGML}.chartshapes+xml"),
        );
    }
    for i in 1..=params.diagram_count {
        add_diagram_overrides(&mut types, i);
    }
    types.into_document()
}

/// Slide parts `1..=slide_count` plus the notes slides listed in `note_slide_nums`.
fn add_slide_overrides(types: &mut ContentTypes, slide_count: usize, note_slide_nums: &[usize]) {
    for i in 1..=slide_count {
        types.add_override(
            format!("/ppt/slides/slide{i}.xml"),
            format!("{CT_PRESENTATIONML}.slide+xml"),
        );
    }
    for &n in note_slide_nums {
        types.add_override(
            format!("/ppt/notesSlides/notesSlide{n}.xml"),
            format!("{CT_PRESENTATIONML}.notesSlide+xml"),
        );
    }
}

/// Chart parts `1..=chart_count`; those in `chartex_indices` are ChartEx charts.
fn add_chart_overrides(types: &mut ContentTypes, chart_count: usize, chartex_indices: &[usize]) {
    for i in 1..=chart_count {
        if chartex_indices.contains(&i) {
            add_chartex_overrides(types, i);
        } else {
            types.add_override(
                format!("/ppt/charts/chart{i}.xml"),
                format!("{CT_DRAWINGML}.chart+xml"),
            );
        }
    }
}

/// A ChartEx chart plus its style and colour-style parts.
fn add_chartex_overrides(types: &mut ContentTypes, i: usize) {
    types.add_override(
        format!("/ppt/charts/style{i}.xml"),
        "application/vnd.ms-office.chartstyle+xml".into(),
    );
    types.add_override(
        format!("/ppt/charts/colors{i}.xml"),
        "application/vnd.ms-office.chartcolorstyle+xml".into(),
    );
    types.add_override(
        format!("/ppt/charts/chartEx{i}.xml"),
        "application/vnd.ms-office.chartex+xml".into(),
    );
}

fn add_default_types(
    types: &mut ContentTypes,
    image_exts: &[String],
    has_fonts: bool,
    template: Option<&TemplatePackage>,
) {
    if has_fonts {
        types.add_default("fntdata", "application/x-fontdata");
    }
    for ext in image_exts {
        types.add_default(ext, image_content_type(&ext.to_ascii_lowercase()));
    }
    if let Some(tpl) = template {
        for (ext, ct) in &tpl.extra_default_types {
            types.add_default(ext, ct);
        }
    }
}

/// Parts present in every package, regardless of template.
fn add_fixed_overrides(types: &mut ContentTypes) {
    let fixed_parts = [
        (
            "/ppt/presentation.xml",
            format!("{CT_PRESENTATIONML}.presentation.main+xml"),
        ),
        (
            "/ppt/presProps.xml",
            format!("{CT_PRESENTATIONML}.presProps+xml"),
        ),
        (
            "/ppt/viewProps.xml",
            format!("{CT_PRESENTATIONML}.viewProps+xml"),
        ),
        (
            "/docProps/core.xml",
            "application/vnd.openxmlformats-package.core-properties+xml".to_string(),
        ),
        (
            "/docProps/app.xml",
            "application/vnd.openxmlformats-officedocument.extended-properties+xml".to_string(),
        ),
    ];
    for (part, ct) in fixed_parts {
        types.add_override(part.to_string(), ct);
    }
}

/// Master, theme and layouts generated by presentlib when no template is supplied.
fn add_builtin_master_overrides(types: &mut ContentTypes, layout_count: usize) {
    types.add_override(
        "/ppt/tableStyles.xml".to_string(),
        format!("{CT_PRESENTATIONML}.tableStyles+xml"),
    );
    types.add_override(
        "/ppt/slideMasters/slideMaster1.xml".to_string(),
        format!("{CT_PRESENTATIONML}.slideMaster+xml"),
    );
    types.add_override(
        "/ppt/theme/theme1.xml".to_string(),
        "application/vnd.openxmlformats-officedocument.theme+xml".to_string(),
    );
    for i in 1..=layout_count.max(1) {
        types.add_override(
            format!("/ppt/slideLayouts/slideLayout{i}.xml"),
            format!("{CT_PRESENTATIONML}.slideLayout+xml"),
        );
    }
}

/// The five parts that make up SmartArt diagram number `i`.
fn add_diagram_overrides(types: &mut ContentTypes, i: usize) {
    let diagram_parts = [
        ("data", format!("{CT_DRAWINGML}.diagramData+xml")),
        ("layout", format!("{CT_DRAWINGML}.diagramLayout+xml")),
        ("quickStyle", format!("{CT_DRAWINGML}.diagramStyle+xml")),
        ("colors", format!("{CT_DRAWINGML}.diagramColors+xml")),
        (
            "drawing",
            "application/vnd.ms-office.drawingml.diagramDrawing+xml".to_string(),
        ),
    ];
    for (name, ct) in diagram_parts {
        types.add_override(format!("/ppt/diagrams/{name}{i}.xml"), ct);
    }
}
