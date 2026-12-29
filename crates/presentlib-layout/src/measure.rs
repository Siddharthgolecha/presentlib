//! Leaf-node intrinsic size measurement for Taffy.

use cosmic_text::FontSystem;
use presentlib_ir::{
    AssetSource, FontResolver, MediaKind, Node, NodeKind, RichSpan, TableCell, Weight,
};
use presentlib_style::ComputedStyle;
use taffy::prelude::*;

use crate::image::{ImageDimsCache, cropped_pixel_size, probe_image_dims, select_responsive_image};
use crate::text::{BulletMetrics, TextConstraints, TextMeasurer};

/// Intrinsic size of a divider along its non-thickness axis.
const DIVIDER_LENGTH_PT: f32 = 20.0;
/// Fallback label-less shape size.
const SHAPE_DEFAULT_SIZE_PT: (f32, f32) = (60.0, 40.0);
/// Image pixels to points (96 dpi to 72 dpi).
const IMAGE_PX_TO_PT: f32 = 0.75;
/// Fallback size when an image's intrinsic dimensions cannot be read.
const IMAGE_FALLBACK_SIZE_PT: (f32, f32) = (160.0, 100.0);
const CHART_DEFAULT_SIZE_PT: (f32, f32) = (320.0, 200.0);
const SMARTART_DEFAULT_WIDTH_PT: f32 = 560.0;
const TABLE_DEFAULT_WIDTH_PT: f32 = 480.0;
const TABLE_ROW_LINE_HEIGHT_RATIO: f32 = 1.45;
const TABLE_ROW_PADDING_PT: f32 = 10.0;
pub const DEFAULT_TABLE_CELL_PADDING: [f32; 4] = [3.0, 6.0, 3.0, 6.0];
const CODEBLOCK_TITLE_HEIGHT_PT: f32 = 24.0;
const CODEBLOCK_LINE_NUM_GUTTER_PT: f32 = 28.0;
const CODEBLOCK_CHAR_WIDTH_RATIO: f32 = 0.62;
const CODEBLOCK_MIN_WIDTH_PT: f32 = 160.0;

/// Host services layout consults: where assets live and how font families resolve.
#[derive(Clone, Copy, Default)]
pub(crate) struct LayoutEnv<'a> {
    pub(crate) assets: AssetSource<'a>,
    pub(crate) resolver: Option<&'a dyn FontResolver>,
    pub(crate) viewport_pt: (f32, f32),
    pub(crate) image_density: f32,
}

#[derive(Clone)]
pub(crate) struct MeasureCtx {
    pub(crate) node: Node,
    pub(crate) style: ComputedStyle,
}

/// Sizing inputs shared by every leaf kind.
struct LeafInputs {
    known: Size<Option<f32>>,
    max_content_w: Option<f32>,
    min_content_w: bool,
}

impl LeafInputs {
    fn new(
        known: Size<Option<f32>>,
        available: Size<AvailableSpace>,
        intrinsic_probe: bool,
    ) -> Self {
        fn definite(space: AvailableSpace) -> Option<f32> {
            match space {
                AvailableSpace::Definite(size) => Some(size.max(0.0)),
                _ => None,
            }
        }

        // Taffy passes content-box availability and adds the insets to the
        // returned measurement. Its known dimensions are border-box sizes.
        let max_content_w = definite(available.width);
        Self {
            known: Size {
                width: known.width.and(max_content_w),
                height: known.height.and(definite(available.height)),
            },
            max_content_w,
            min_content_w: intrinsic_probe && available.width == AvailableSpace::MinContent,
        }
    }

    /// Measured content size, honoring any dimension Taffy already knows.
    fn content_size(&self, (w, h): (f32, f32)) -> Size<f32> {
        Size {
            width: self.known.width.unwrap_or(w),
            height: self.known.height.unwrap_or(h),
        }
    }
}

/// Everything leaf measurement needs besides the node itself: fonts, host services and the
/// per-pass image cache.
pub(crate) struct LeafMeasurer<'a> {
    pub(crate) font_system: &'a mut FontSystem,
    pub(crate) env: LayoutEnv<'a>,
    pub(crate) img_cache: &'a mut ImageDimsCache,
}

impl LeafMeasurer<'_> {
    pub(crate) fn measure(
        &mut self,
        ctx: &MeasureCtx,
        known_dims: Size<Option<f32>>,
        available_space: Size<AvailableSpace>,
        intrinsic_probe: bool,
    ) -> Size<f32> {
        let inputs = LeafInputs::new(known_dims, available_space, intrinsic_probe);
        let max_content_w = inputs.max_content_w;
        let style = &ctx.style;

        match &ctx.node.kind {
            NodeKind::Text {
                paragraphs, wrap, ..
            } => measure_text(
                &mut self.text(),
                &inputs,
                style,
                paragraphs,
                inputs.min_content_w,
                TextConstraints {
                    font_size_override: None,
                    max_width_pt: inputs.max_content_w,
                    wrap: *wrap,
                    tab_stops: ctx.node.attrs.get("tab-stops").map(String::as_str),
                },
            ),
            NodeKind::Bullets {
                items,
                marker,
                indent_pt,
                item_gap_pt,
                ..
            } => {
                let bullets = BulletMetrics {
                    marker: *marker,
                    indent_pt: *indent_pt,
                    item_gap_pt: *item_gap_pt,
                };
                measure_bullets(&mut self.text(), &inputs, style, items, bullets)
            }
            NodeKind::Divider {
                vertical,
                thickness_pt,
            } => measure_divider(&inputs, *vertical, *thickness_pt),
            NodeKind::Shape { label, .. } => {
                measure_shape(&mut self.text(), &inputs, style, label.as_deref())
            }
            NodeKind::Checkbox { label, .. } => {
                let label_offset = if label.is_empty() { 0.0 } else { 18.0 };
                let (width, height) = self.text().measure_paragraphs(
                    std::slice::from_ref(label),
                    style,
                    TextConstraints::wrapping(max_content_w.map(|w| (w - label_offset).max(1.0))),
                );
                inputs.content_size((
                    if label.is_empty() {
                        12.0
                    } else {
                        width + label_offset
                    },
                    height.max(12.0),
                ))
            }
            NodeKind::Image { crop, .. } => {
                let selected = select_responsive_image(
                    &ctx.node,
                    inputs.known.width.or(inputs.max_content_w),
                    self.env.viewport_pt,
                    self.env.image_density,
                );
                measure_image(
                    &inputs,
                    &selected.src,
                    *crop,
                    self.env.assets,
                    self.img_cache,
                )
            }
            NodeKind::Svg { view_box, .. } => measure_svg(&inputs, *view_box),
            NodeKind::Icon { .. } => inputs.content_size((24.0, 24.0)),
            NodeKind::Diagram { .. } => {
                inputs.content_size((max_content_w.unwrap_or(560.0), 240.0))
            }
            NodeKind::Model3d { .. } => inputs.content_size((180.0, 180.0)),
            NodeKind::Media { kind, .. } => measure_media(&inputs, *kind),
            NodeKind::Math { latex } => {
                inputs.content_size(presentlib_math::measure_math_with_text_font(
                    latex,
                    style.font_size,
                    &style.font_family,
                ))
            }
            NodeKind::CodeBlock {
                code,
                line_numbers,
                title,
                ..
            } => {
                let flags = CodeBlockFlags {
                    line_numbers: *line_numbers,
                    has_title: title.is_some(),
                };
                measure_code_block(&inputs, style, code, flags)
            }
            NodeKind::Chart(_) => inputs.content_size((
                max_content_w.unwrap_or(CHART_DEFAULT_SIZE_PT.0),
                CHART_DEFAULT_SIZE_PT.1,
            )),
            NodeKind::SmartArt(spec) => measure_smartart(&inputs, spec.kind.default_height_pt()),
            NodeKind::Table {
                rows, col_widths, ..
            } => measure_table(&mut self.text(), &inputs, style, rows, col_widths),
            _ => inputs.content_size((0.0, 0.0)),
        }
    }

    fn text(&mut self) -> TextMeasurer<'_> {
        TextMeasurer {
            font_system: &mut *self.font_system,
            resolver: self.env.resolver,
        }
    }
}

fn measure_text(
    text: &mut TextMeasurer<'_>,
    inputs: &LeafInputs,
    style: &ComputedStyle,
    paragraphs: &[Vec<RichSpan>],
    min_content: bool,
    constraints: TextConstraints<'_>,
) -> Size<f32> {
    let measured = if min_content && constraints.wrap {
        text.measure_min_content(paragraphs, style, constraints)
    } else {
        text.measure_paragraphs(paragraphs, style, constraints)
    };
    inputs.content_size(measured)
}

fn measure_divider(inputs: &LeafInputs, vertical: bool, thickness_pt: f32) -> Size<f32> {
    if vertical {
        inputs.content_size((thickness_pt, DIVIDER_LENGTH_PT))
    } else {
        inputs.content_size((DIVIDER_LENGTH_PT, thickness_pt))
    }
}

/// Labelled shapes size to their wrapped label; label-less ones use a default box.
fn measure_shape(
    text: &mut TextMeasurer<'_>,
    inputs: &LeafInputs,
    style: &ComputedStyle,
    label: Option<&[Vec<RichSpan>]>,
) -> Size<f32> {
    let content = match label {
        Some(paras) if inputs.min_content_w => {
            text.measure_min_content(paras, style, TextConstraints::wrapping(None))
        }
        Some(paras) => text.measure_paragraphs(
            paras,
            style,
            TextConstraints::wrapping(inputs.max_content_w),
        ),
        None => SHAPE_DEFAULT_SIZE_PT,
    };
    inputs.content_size(content)
}

fn measure_media(inputs: &LeafInputs, kind: MediaKind) -> Size<f32> {
    match kind {
        MediaKind::Video => inputs.content_size((320.0, 180.0)),
        MediaKind::Audio => inputs.content_size((260.0, 56.0)),
    }
}

/// SmartArt fills the available width and takes its kind's default height.
fn measure_smartart(inputs: &LeafInputs, default_height_pt: f32) -> Size<f32> {
    Size {
        width: inputs
            .known
            .width
            .unwrap_or(inputs.max_content_w.unwrap_or(SMARTART_DEFAULT_WIDTH_PT)),
        height: inputs.known.height.unwrap_or(default_height_pt),
    }
}

/// Natural size of an inline SVG, scaled to whichever dimension Taffy already knows.
fn measure_svg(inputs: &LeafInputs, view_box: Option<[f32; 4]>) -> Size<f32> {
    let nat = match view_box {
        Some([_, _, w, h]) if w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 => (w, h),
        _ => (120.0, 120.0),
    };
    let known_w = inputs.known.width.filter(|w| w.is_finite() && *w >= 0.0);
    let known_h = inputs.known.height.filter(|h| h.is_finite() && *h >= 0.0);
    match (known_w, known_h) {
        (Some(w), Some(h)) => Size {
            width: w,
            height: h,
        },
        (Some(w), None) => Size {
            width: w,
            height: w * (nat.1 / nat.0),
        },
        (None, Some(h)) => Size {
            width: h * (nat.0 / nat.1),
            height: h,
        },
        (None, None) => Size {
            width: nat.0,
            height: nat.1,
        },
    }
}

fn measure_bullets(
    text: &mut TextMeasurer<'_>,
    inputs: &LeafInputs,
    style: &ComputedStyle,
    items: &[presentlib_ir::BulletItem],
    bullets: BulletMetrics,
) -> Size<f32> {
    let content = text.measure_bullets(items, bullets, style, inputs.max_content_w);
    inputs.content_size(content)
}

struct CodeBlockFlags {
    line_numbers: bool,
    has_title: bool,
}

/// Monospace block: widest line times an average glyph width, one line height per line.
fn measure_code_block(
    inputs: &LeafInputs,
    style: &ComputedStyle,
    code: &str,
    flags: CodeBlockFlags,
) -> Size<f32> {
    let line_count = code.split('\n').count().max(1);
    let max_chars = code
        .split('\n')
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(0);
    let gutter = if flags.line_numbers {
        CODEBLOCK_LINE_NUM_GUTTER_PT
    } else {
        0.0
    };
    let content_w = (max_chars as f32 * style.font_size * CODEBLOCK_CHAR_WIDTH_RATIO + gutter)
        .max(CODEBLOCK_MIN_WIDTH_PT);
    let content_w = match inputs.max_content_w {
        Some(mw) => content_w.min(mw),
        None => content_w,
    };
    let title_h = if flags.has_title {
        CODEBLOCK_TITLE_HEIGHT_PT
    } else {
        0.0
    };
    let line_h = style.font_size * style.line_height;
    let content_h = (line_count as f32) * line_h + title_h;
    inputs.content_size((content_w, content_h))
}

/// Table: one estimated row height per row (at least one row).
/// Minimum row heights measured with the native table's cell font and padding.
/// Merged cells contribute their deficit across the rows they span.
pub(crate) fn required_table_row_heights(
    text: &mut TextMeasurer<'_>,
    style: &ComputedStyle,
    rows: &[Vec<TableCell>],
    weights: &[f32],
    width: f32,
) -> Vec<f32> {
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
    let fractions = presentlib_ir::table_column_fractions(weights, cols);
    let baseline = style.font_size * TABLE_ROW_LINE_HEIGHT_RATIO + TABLE_ROW_PADDING_PT;
    let mut heights = vec![20.0_f32; rows.len()];
    let mut spans = Vec::new();
    let mut cell_style = style.clone();
    for (ri, row) in rows.iter().enumerate() {
        for (ci, cell) in row.iter().enumerate() {
            if cell.merged_h || cell.merged_v {
                continue;
            }
            let colspan = cell.colspan.max(1).min(cols - ci);
            let rowspan = cell.rowspan.max(1).min(rows.len() - ri);
            let cell_width = width * fractions[ci..ci + colspan].iter().sum::<f32>();
            let padding = cell.padding.unwrap_or(DEFAULT_TABLE_CELL_PADDING);
            let available = (cell_width - padding[1] - padding[3]).max(1.0);
            cell_style.font_weight = if cell.header {
                Weight::Bold
            } else {
                Weight::Regular
            };
            let fallback;
            let paragraphs = if cell.paragraphs.is_empty() {
                fallback = vec![cell.spans.clone()];
                &fallback
            } else {
                &cell.paragraphs
            };
            cell_style.font_size = table_cell_font_size(paragraphs, style.font_size);
            let (_, measured) = text.measure_paragraphs(
                paragraphs,
                &cell_style,
                TextConstraints::wrapping(Some(available)),
            );
            let required = measured + padding[0] + padding[2];
            let required = if paragraphs
                .iter()
                .flatten()
                .any(|span| span.font_size.is_some())
            {
                required
            } else {
                required.max(baseline)
            };
            if rowspan == 1 {
                heights[ri] = heights[ri].max(required);
            } else {
                spans.push((ri, rowspan, required));
            }
        }
    }
    for (start, count, required) in spans {
        let current: f32 = heights[start..start + count].iter().sum();
        let extra = ((required - current) / count as f32).max(0.0);
        for height in &mut heights[start..start + count] {
            *height += extra;
        }
    }
    heights
}

/// Resolve the line-size basis from the styled runs in a table cell.
pub fn table_cell_font_size(paragraphs: &[Vec<RichSpan>], default: f32) -> f32 {
    let mut sizes = paragraphs.iter().flatten().map(|span| span.font_size);
    // An unstyled run uses the table size. Cells with only explicit runs can use
    // their smallest size as the base; larger runs contribute their own line metrics.
    sizes
        .try_fold(f32::INFINITY, |min, size| size.map(|size| min.min(size)))
        .filter(|size| size.is_finite())
        .unwrap_or(default)
}

fn measure_table(
    text: &mut TextMeasurer<'_>,
    inputs: &LeafInputs,
    style: &ComputedStyle,
    rows: &[Vec<TableCell>],
    weights: &[f32],
) -> Size<f32> {
    let width = inputs.max_content_w.unwrap_or(TABLE_DEFAULT_WIDTH_PT);
    let heights = required_table_row_heights(text, style, rows, weights, width);
    inputs.content_size((width, heights.iter().sum()))
}

fn measure_image(
    inputs: &LeafInputs,
    src: &str,
    crop: Option<[f32; 4]>,
    assets: AssetSource<'_>,
    img_cache: &mut ImageDimsCache,
) -> Size<f32> {
    let (nat_w, nat_h) = match probe_image_dims(src, assets, img_cache) {
        Some((iw, ih)) if iw > 0 && ih > 0 => {
            let (cw, ch) = cropped_pixel_size(iw, ih, crop.unwrap_or([0.0, 0.0, 0.0, 0.0]));
            (cw * IMAGE_PX_TO_PT, ch * IMAGE_PX_TO_PT)
        }
        _ => IMAGE_FALLBACK_SIZE_PT,
    };
    match (inputs.known.width, inputs.known.height) {
        (Some(w), Some(h)) => Size {
            width: w,
            height: h,
        },
        (Some(w), None) => Size {
            width: w,
            height: w * (nat_h / nat_w),
        },
        (None, Some(h)) => Size {
            width: h * (nat_w / nat_h),
            height: h,
        },
        (None, None) => {
            let max_w = inputs.max_content_w.unwrap_or(nat_w);
            if nat_w > max_w && nat_w > 0.0 {
                let scale = max_w / nat_w;
                Size {
                    width: nat_w * scale,
                    height: nat_h * scale,
                }
            } else {
                Size {
                    width: nat_w,
                    height: nat_h,
                }
            }
        }
    }
}
