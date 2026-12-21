use presentlib_ir::{
    Color, HAlign, RichSpan, SmartArtColorScheme, SmartArtItem, SmartArtSpec, Theme, VAlign,
};

use super::MIN_FONT_SIZE_PT;
use super::text_fit::{AutofitBox, autofit_text};
use super::types::*;
use crate::{ItemColorQuery, deterministic_guid, resolve_item_color};

const CHEVRON_PAD_X_WIDTH_RATIO: f32 = 0.14;
const CHEVRON_PAD_X_HEIGHT_RATIO: f32 = 0.45;
const ELLIPSE_PAD_RATIO: f32 = 0.14;
const TRIANGLE_PAD_X_RATIO: f32 = 0.24;
const TRIANGLE_PAD_Y_RATIO: f32 = 0.26;
const TRAPEZOID_PAD_X_INSET_FACTOR: f32 = 0.55;
const TRAPEZOID_PAD_X_BASE_FACTOR: f32 = 0.06;

const MIN_SHAPE_SIZE_PT: f32 = 8.0;
const MAX_BASE_FONT_SIZE_PT: f32 = 22.0;
const MAX_BASE_TITLE_SIZE_PT: f32 = 24.0;
const TITLE_FONT_SCALE_WITH_BODY: f32 = 1.1;

const INLINE_IMAGE_HEIGHT_RATIO: f32 = 0.64;
const INLINE_IMAGE_MIN_SIZE_PT: f32 = 18.0;
const INLINE_IMAGE_MAX_SIZE_PT: f32 = 44.0;
const INLINE_IMAGE_MAX_WIDTH_RATIO: f32 = 0.30;
const INLINE_IMAGE_OFFSET_X_PT: f32 = 8.0;
const INLINE_IMAGE_TEXT_GAP_PT: f32 = 6.0;
const INLINE_IMAGE_CORNER_RADIUS_PT: f32 = 4.0;

/// Whether a connector is drawn with an arrowhead at its last point.
#[derive(Clone, Copy)]
pub(super) enum ConnectorEnd {
    Plain,
    Arrow,
}

/// Geometry, paint, and text of one diagram shape, as passed to [`LayoutBuilder::push_shape`].
pub(super) struct ShapeSpec {
    pub(super) name: String,
    pub(super) geom: DiagramGeom,
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) w: f32,
    pub(super) h: f32,
    pub(super) fill: Color,
    pub(super) fill_opacity: f32,
    pub(super) stroke: Option<(Color, f32)>,
    pub(super) title: Vec<RichSpan>,
    pub(super) body: Vec<Vec<RichSpan>>,
    pub(super) text_color: Color,
    pub(super) h_align: HAlign,
    pub(super) v_align: VAlign,
}

pub(super) struct LayoutBuilder<'a> {
    pub(super) spec: &'a SmartArtSpec,
    pub(super) style: &'a SmartArtStyleCtx,
    pub(super) theme: &'a Theme,
    pub(super) salt: u64,
    pub(super) next_id: u64,
    pub(super) shapes: Vec<DiagramShape>,
    pub(super) connectors: Vec<DiagramConnector>,
    pub(super) diagnostics: Vec<SmartArtLint>,
    pub(super) assistants: std::collections::HashSet<usize>,
    addresses: std::collections::HashMap<*const SmartArtItem, DiagramAddress>,
}

fn item_addresses(
    items: &[SmartArtItem],
) -> std::collections::HashMap<*const SmartArtItem, DiagramAddress> {
    fn add(
        items: &[SmartArtItem],
        level: usize,
        branch: usize,
        result: &mut std::collections::HashMap<*const SmartArtItem, DiagramAddress>,
    ) {
        if level >= crate::MAX_SMARTART_DEPTH {
            return;
        }
        for item in items {
            let index = result.len();
            let branch = if level <= 1 { index } else { branch };
            result.insert(
                item,
                DiagramAddress {
                    item: index,
                    level,
                    branch,
                },
            );
            add(&item.children, level + 1, branch, result);
        }
    }
    let mut addresses = std::collections::HashMap::new();
    add(items, 0, 0, &mut addresses);
    addresses
}

impl<'a> LayoutBuilder<'a> {
    pub(super) fn new(
        spec: &'a SmartArtSpec,
        style: &'a SmartArtStyleCtx,
        theme: &'a Theme,
    ) -> Self {
        let mut salt = 0x51A7_A170u64 ^ (spec.kind as u64).wrapping_mul(0x9E37_79B9);
        for item in &spec.items {
            for b in item.plain_title().bytes() {
                salt = salt.wrapping_mul(31).wrapping_add(b as u64);
            }
        }
        Self {
            spec,
            style,
            theme,
            salt,
            next_id: 100,
            shapes: Vec::new(),
            connectors: Vec::new(),
            diagnostics: Vec::new(),
            assistants: std::collections::HashSet::new(),
            addresses: item_addresses(&spec.items),
        }
    }

    pub(super) fn alloc_guid(&mut self) -> String {
        self.next_id += 1;
        deterministic_guid(self.salt, self.next_id)
    }

    pub(super) fn gap(&self, default_pt: f32) -> f32 {
        let gap = self.spec.gap_pt.or(self.style.gap_pt).unwrap_or(default_pt);
        if gap.is_finite() {
            gap.clamp(0.0, 200.0)
        } else {
            default_pt
        }
    }

    pub(super) fn radius(&self, item: &SmartArtItem) -> f32 {
        let radius = item.border_radius.unwrap_or(self.style.border_radius_pt);
        if radius.is_finite() {
            radius.clamp(0.0, 200.0)
        } else {
            self.style.border_radius_pt
        }
    }

    pub(super) fn item_fill(&self, item: &SmartArtItem, idx: usize, total: usize) -> Color {
        resolve_item_color(
            self.theme,
            ItemColorQuery {
                scheme: self.spec.color_scheme,
                explicit: item.fill,
                spec_colors: &self.spec.colors,
                idx,
                total,
            },
        )
    }

    pub(super) fn item_stroke(
        &self,
        item: &SmartArtItem,
        idx: usize,
        total: usize,
        default: Option<(Color, f32)>,
    ) -> Option<(Color, f32)> {
        if let Some(c) = item.border_color {
            Some((c, item.border_width.unwrap_or(1.0)))
        } else if self.spec.color_scheme == SmartArtColorScheme::DarkOutline {
            let base = resolve_item_color(
                self.theme,
                ItemColorQuery {
                    scheme: SmartArtColorScheme::Colorful,
                    explicit: item.fill,
                    spec_colors: &self.spec.colors,
                    idx,
                    total,
                },
            );
            Some((base, 1.75))
        } else {
            default
        }
    }

    pub(super) fn push_shape(&mut self, spec: ShapeSpec) {
        let ShapeSpec {
            name,
            geom,
            x,
            y,
            w,
            h,
            fill,
            fill_opacity,
            stroke,
            title,
            body,
            text_color,
            h_align,
            v_align,
        } = spec;
        let w = w.max(MIN_SHAPE_SIZE_PT);
        let h = h.max(MIN_SHAPE_SIZE_PT);
        let (pad_x, pad_y) = text_padding(geom, w, h);

        let (base_title, base_fs) = base_font_sizes(self.style.font_size_pt, !body.is_empty());

        let (title_size_pt, font_size_pt, overflowed) = autofit_text(
            &title,
            &body,
            AutofitBox {
                usable_w: w - 2.0 * pad_x,
                usable_h: h - 2.0 * pad_y,
                base_title_pt: base_title,
                base_body_pt: base_fs,
            },
        );

        if overflowed {
            self.diagnostics
                .push(self.overflow_lint(&name, &title, w, h));
        }

        let model_id = self.alloc_guid();
        self.shapes.push(DiagramShape {
            model_id,
            semantic_id: None,
            animation_address: None,
            name,
            geom,
            x,
            y,
            w,
            h,
            fill,
            fill_opacity,
            fill_gradient: None,
            stroke,
            shadow: None,
            title,
            body,
            text_color,
            font_family: self.style.font_family.clone(),
            title_size_pt,
            font_size_pt,
            h_align,
            v_align,
            pad_x,
            pad_y,
            text_offset_x: 0.0,
            text_offset_y: 0.0,
            image: None,
            href: None,
            is_chrome: false,
        });
    }

    fn overflow_lint(&self, name: &str, title: &[RichSpan], w: f32, h: f32) -> SmartArtLint {
        let label: String = title.iter().map(|s| s.text.as_str()).collect();
        SmartArtLint {
            is_error: false,
            message: format!(
                "SmartArt ({}) item '{}' overflows its node box ({:.0}x{:.0}pt) even at {}pt autofit floor",
                self.spec.kind.as_str(),
                if label.is_empty() {
                    name
                } else {
                    label.as_str()
                },
                w,
                h,
                MIN_FONT_SIZE_PT
            ),
        }
    }

    /// Attach an optional item `href` and inline avatar/thumbnail `img` to the most recently pushed shape.
    pub(super) fn attach_item_extras(&mut self, item: &SmartArtItem, circular_avatar: bool) {
        self.bind_item(item);
        let Some(sh) = self.shapes.last_mut() else {
            return;
        };
        sh.href = item.href.clone();
        if let Some(ref src) = item.image
            && !src.trim().is_empty()
            && sh.image.is_none()
        {
            let size = (sh.h * INLINE_IMAGE_HEIGHT_RATIO)
                .clamp(INLINE_IMAGE_MIN_SIZE_PT, INLINE_IMAGE_MAX_SIZE_PT)
                .min(sh.w * INLINE_IMAGE_MAX_WIDTH_RATIO);
            let ix = sh.x + INLINE_IMAGE_OFFSET_X_PT;
            let iy = sh.y + (sh.h - size) * 0.5;
            sh.image = Some(DiagramImage {
                src: src.clone(),
                x: ix,
                y: iy,
                w: size,
                h: size,
                circular: circular_avatar,
                radius_pt: if circular_avatar {
                    size * 0.5
                } else {
                    INLINE_IMAGE_CORNER_RADIUS_PT
                },
            });
            // Shift text right of avatar
            sh.text_offset_x += (size + INLINE_IMAGE_TEXT_GAP_PT) * 0.5;
        }
    }

    pub(super) fn bind_item(&mut self, item: &SmartArtItem) {
        if let Some(shape) = self.shapes.last_mut() {
            shape.animation_address = self.addresses.get(&(item as *const SmartArtItem)).copied();
            if let Some(address) = shape.animation_address
                && item.role == presentlib_ir::SmartArtRole::Assistant
            {
                self.assistants.insert(address.item);
            }
        }
    }

    pub(super) fn push_connector(
        &mut self,
        points: Vec<(f32, f32)>,
        color: Color,
        width_pt: f32,
        end: ConnectorEnd,
    ) {
        if points.len() < 2 {
            return;
        }
        let model_id = self.alloc_guid();
        self.connectors.push(DiagramConnector {
            model_id,
            points,
            color,
            width_pt,
            arrow_end: matches!(end, ConnectorEnd::Arrow),
            animation_address: None,
        });
    }

    pub(super) fn bind_connector(&mut self, item: &SmartArtItem) {
        if let Some(connector) = self.connectors.last_mut() {
            connector.animation_address =
                self.addresses.get(&(item as *const SmartArtItem)).copied();
        }
    }
}

/// Compute base `(title_size_pt, body_size_pt)` from the style font size and whether body text is present.
fn base_font_sizes(style_font_size_pt: f32, has_body: bool) -> (f32, f32) {
    let base_fs = style_font_size_pt.clamp(MIN_FONT_SIZE_PT, MAX_BASE_FONT_SIZE_PT);
    let base_title = if has_body {
        (base_fs * TITLE_FONT_SCALE_WITH_BODY).min(MAX_BASE_TITLE_SIZE_PT)
    } else {
        base_fs
    };
    (base_title, base_fs)
}

/// Horizontal and vertical text inset for a shape of `w` x `h`, keeping text inside its geometry.
fn text_padding(geom: DiagramGeom, w: f32, h: f32) -> (f32, f32) {
    match geom {
        DiagramGeom::Chevron | DiagramGeom::HomePlate => (
            (w * CHEVRON_PAD_X_WIDTH_RATIO).min(h * CHEVRON_PAD_X_HEIGHT_RATIO) + 4.0,
            6.0,
        ),
        DiagramGeom::Ellipse => (w * ELLIPSE_PAD_RATIO, h * ELLIPSE_PAD_RATIO),
        DiagramGeom::Triangle | DiagramGeom::InvertedTriangle => {
            (w * TRIANGLE_PAD_X_RATIO, h * TRIANGLE_PAD_Y_RATIO)
        }
        DiagramGeom::Trapezoid { top_inset_ratio } => (
            w * (top_inset_ratio * TRAPEZOID_PAD_X_INSET_FACTOR + TRAPEZOID_PAD_X_BASE_FACTOR),
            4.0,
        ),
        DiagramGeom::InvertedTrapezoid { bottom_inset_ratio } => (
            w * (bottom_inset_ratio * TRAPEZOID_PAD_X_INSET_FACTOR + TRAPEZOID_PAD_X_BASE_FACTOR),
            4.0,
        ),
        _ => (10.0, 6.0),
    }
}

pub(super) fn item_body_with_children(item: &SmartArtItem) -> Vec<Vec<RichSpan>> {
    let mut paras = item.body.clone();
    for ch in &item.children {
        let mut line = vec![RichSpan::plain("• ")];
        line.extend(ch.title.clone());
        paras.push(line);
    }
    paras
}
