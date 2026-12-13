//! Connector lines with optional arrow heads and a midpoint label.

use presentlib_ir::{ArrowHead, Color, ConnectorRoute, ConnectorRouting};
use presentlib_layout::LayoutNode;

use crate::escape::svg_escape;
use crate::renderer::SvgRenderer;

/// Connector colour used when neither the node nor the theme provides one.
const CONNECTOR_FALLBACK_COLOR: Color = Color::rgb(51, 51, 51);
/// Default connector stroke width (pt).
const CONNECTOR_DEFAULT_STROKE_PT: f32 = 1.5;
/// Connector label font size (pt).
const CONNECTOR_LABEL_FONT_PT: f32 = 9.5;
/// Gap (pt) between a connector's midpoint and its label baseline.
const CONNECTOR_LABEL_GAP_PT: f32 = 4.0;

/// A connector node's presentation.
pub(crate) struct ConnectorSpec<'a> {
    pub routing: ConnectorRouting,
    pub arrow: ArrowHead,
    pub dashed: bool,
    pub label: Option<&'a str>,
}

fn connector_path(routing: ConnectorRouting, (x1, y1, x2, y2): (f32, f32, f32, f32)) -> String {
    let mx = (x1 + x2) * 0.5;
    match routing {
        ConnectorRouting::Straight => format!("M {x1:.2} {y1:.2} L {x2:.2} {y2:.2}"),
        ConnectorRouting::Elbow => {
            format!("M {x1:.2} {y1:.2} L {mx:.2} {y1:.2} L {mx:.2} {y2:.2} L {x2:.2} {y2:.2}")
        }
        ConnectorRouting::Curved => {
            format!("M {x1:.2} {y1:.2} C {mx:.2} {y1:.2}, {mx:.2} {y2:.2}, {x2:.2} {y2:.2}")
        }
    }
}

/// `M x y L x y ...` through every point of an explicit route.
fn route_path(route: &ConnectorRoute) -> String {
    let mut d = String::new();
    for (i, (x, y)) in route.points.iter().enumerate() {
        let cmd = if i == 0 { 'M' } else { 'L' };
        d.push_str(&format!("{cmd} {x:.2} {y:.2} "));
    }
    d.trim_end().to_string()
}

impl SvgRenderer<'_> {
    pub(crate) fn emit_connector(
        &mut self,
        ln: &LayoutNode,
        spec: &ConnectorSpec<'_>,
        opacity: &str,
    ) {
        let r = ln.rect;
        let points = ln
            .connector_points
            .unwrap_or((r.x, r.y, r.x + r.width, r.y));
        let (x1, y1, x2, y2) = points;
        let clr_css = self.connector_color(ln).to_css();
        let sw = if ln.style.border_width > 0.0 {
            ln.style.border_width
        } else {
            CONNECTOR_DEFAULT_STROKE_PT
        };
        let dash = if spec.dashed {
            " stroke-dasharray=\"5,3\""
        } else {
            ""
        };
        let marker_attrs = self.arrow_markers(spec.arrow, &clr_css);
        let route = ln.connector_route.as_ref().filter(|r| r.points.len() >= 2);
        let d = match route {
            Some(route) => route_path(route),
            None => connector_path(spec.routing, points),
        };
        self.out.push_str(&format!(
            "  <path d=\"{d}\" fill=\"none\" stroke=\"{clr_css}\" stroke-width=\"{sw:.2}\"{dash}{marker_attrs}{opacity}/>\n"
        ));
        if let Some(lbl) = spec.label
            && !lbl.trim().is_empty()
        {
            if let Some((lx, ly)) = route.and_then(|r| r.label_at) {
                // Label centred on its reserved spot; a halo in the theme background keeps it
                // legible over the line.
                let halo = self.theme.background.to_css();
                self.out.push_str(&format!(
                    "  <text x=\"{lx:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-family=\"{}\" font-size=\"{CONNECTOR_LABEL_FONT_PT}\" fill=\"{clr_css}\" stroke=\"{halo}\" stroke-width=\"3\" stroke-linejoin=\"round\" paint-order=\"stroke\">{}</text>\n",
                    ly + CONNECTOR_LABEL_FONT_PT * 0.35,
                    self.font_css().family(&self.theme.body_font),
                    svg_escape(lbl)
                ));
                return;
            }
            let mx = (x1 + x2) * 0.5;
            let my = (y1 + y2) * 0.5;
            self.out.push_str(&format!(
                "  <text x=\"{mx:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-family=\"{}\" font-size=\"{CONNECTOR_LABEL_FONT_PT}\" fill=\"{clr_css}\">{}</text>\n",
                my - CONNECTOR_LABEL_GAP_PT,
                self.font_css().family(&self.theme.body_font),
                svg_escape(lbl)
            ));
        }
    }

    fn connector_color(&self, ln: &LayoutNode) -> Color {
        ln.style.border_color.unwrap_or_else(|| {
            if ln.style.color != Color::BLACK {
                ln.style.color
            } else {
                self.theme
                    .resolve_color("border")
                    .unwrap_or(CONNECTOR_FALLBACK_COLOR)
            }
        })
    }

    /// Register an arrow-head `<marker>` in `defs` and return the `marker-start/end` attributes.
    fn arrow_markers(&mut self, arrow: ArrowHead, clr_css: &str) -> String {
        self.def_counter += 1;
        let mid = format!("conn-arrow-{}", self.def_counter);
        if arrow == ArrowHead::None {
            return String::new();
        }
        self.defs.push_str(&format!(
            "    <marker id=\"{mid}\" viewBox=\"0 0 10 10\" refX=\"8\" refY=\"5\" markerWidth=\"6\" markerHeight=\"6\" orient=\"auto-start-reverse\"><path d=\"M 0 1 L 10 5 L 0 9 z\" fill=\"{clr_css}\"/></marker>\n"
        ));
        let mut attrs = String::new();
        if matches!(arrow, ArrowHead::End | ArrowHead::Both) {
            attrs.push_str(&format!(" marker-end=\"url(#{mid})\""));
        }
        if matches!(arrow, ArrowHead::Start | ArrowHead::Both) {
            attrs.push_str(&format!(" marker-start=\"url(#{mid})\""));
        }
        attrs
    }
}
