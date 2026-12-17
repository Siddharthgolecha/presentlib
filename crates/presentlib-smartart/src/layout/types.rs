use presentlib_ir::{Color, HAlign, RichSpan, Theme, VAlign};

#[derive(Debug, Clone)]
pub struct SmartArtStyleCtx {
    pub font_family: String,
    pub font_size_pt: f32,
    pub text_color: Color,
    pub border_radius_pt: f32,
    pub gap_pt: Option<f32>,
}

impl SmartArtStyleCtx {
    pub fn from_theme(theme: &Theme) -> Self {
        let body = theme.text_styles.get("body");
        Self {
            font_family: body
                .map(|b| b.font_family.clone())
                .unwrap_or_else(|| theme.body_font.clone()),
            font_size_pt: body.map(|b| b.font_size).unwrap_or(13.0),
            text_color: body.map(|b| b.color).unwrap_or(Color::DEFAULT_TEXT),
            border_radius_pt: 6.0,
            gap_pt: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DiagramGeom {
    Rect,
    RoundRect { radius_pt: f32 },
    Chevron,
    HomePlate,
    Ellipse,
    Trapezoid { top_inset_ratio: f32 },
    InvertedTrapezoid { bottom_inset_ratio: f32 },
    Triangle,
    InvertedTriangle,
    RightArrow,
}

#[derive(Debug, Clone)]
pub struct DiagramImage {
    pub src: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub circular: bool,
    pub radius_pt: f32,
}

#[derive(Debug, Clone)]
pub struct DiagramShape {
    /// Presentation node GUID (links `drawingN.xml` to `dataN.xml`).
    pub model_id: String,
    pub semantic_id: Option<String>,
    pub animation_address: Option<DiagramAddress>,
    pub name: String,
    pub geom: DiagramGeom,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub fill: Color,
    pub fill_opacity: f32,
    /// Optional 2-stop vertical gradient fill `(top_color, bottom_color)` for `QuickStyle::Gradient`.
    pub fill_gradient: Option<(Color, Color)>,
    pub stroke: Option<(Color, f32)>,
    /// Optional drop shadow `(dx_pt, dy_pt, blur_pt)` for `QuickStyle::Subtle` / `Elevated`.
    pub shadow: Option<(f32, f32, f32)>,
    pub title: Vec<RichSpan>,
    pub body: Vec<Vec<RichSpan>>,
    pub text_color: Color,
    pub font_family: String,
    pub title_size_pt: f32,
    pub font_size_pt: f32,
    pub h_align: HAlign,
    pub v_align: VAlign,
    pub pad_x: f32,
    pub pad_y: f32,
    /// Optional text center offset (pt) for shapes like Venn lobes, Target rings, or Pyramid apexes.
    pub text_offset_x: f32,
    pub text_offset_y: f32,
    /// Optional clipped image rendered inside/beside this shape.
    pub image: Option<DiagramImage>,
    /// Optional item-level hyperlink.
    pub href: Option<String>,
    /// Decorative/chrome shapes (badges, axis headers) skip QuickStyle Outline/Gradient overrides.
    pub is_chrome: bool,
}

/// The item's address in the source hierarchy, independent of paint order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiagramAddress {
    pub item: usize,
    pub level: usize,
    pub branch: usize,
}

#[derive(Debug, Clone)]
pub struct DiagramConnector {
    pub model_id: String,
    pub points: Vec<(f32, f32)>,
    pub color: Color,
    pub width_pt: f32,
    pub arrow_end: bool,
    pub animation_address: Option<DiagramAddress>,
}

#[derive(Debug, Clone)]
pub struct SmartArtLint {
    pub is_error: bool,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct SmartArtLayoutResult {
    pub shapes: Vec<DiagramShape>,
    pub connectors: Vec<DiagramConnector>,
    pub diagnostics: Vec<SmartArtLint>,
}

impl SmartArtLayoutResult {
    /// Collect all unique image `src` strings referenced by shapes in this layout.
    pub fn image_sources(&self) -> Vec<String> {
        let mut out = Vec::new();
        for sh in &self.shapes {
            if let Some(img) = &sh.image
                && !img.src.is_empty()
                && !out.contains(&img.src)
            {
                out.push(img.src.clone());
            }
        }
        out
    }
}
