use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use presentlib_ir::{ArrowHead, Color, ConnectorRoute, ConnectorRouting, ShapeKind};
use presentlib_layout::diagram::{
    DiagramElement, DiagramElementKind, DiagramOutput, DiagramOutputMode, DiagramRequest,
    RenderedDiagram,
};
use serde::Deserialize;

use super::media::{png_image, svg_image};

/// Largest accepted native viewport side (pt).
const MAX_VIEWPORT_PT: f32 = 100_000.0;
const MAX_NATIVE_ELEMENTS: usize = 10_000;
const MAX_CONNECTOR_POINTS: usize = 1024;
const DEFAULT_BORDER_WIDTH_PT: f32 = 1.25;
const DEFAULT_FONT_SIZE_PT: f32 = 11.0;
const FONT_SIZE_RANGE_PT: std::ops::RangeInclusive<f32> = 0.1..=1_000.0;

#[derive(Deserialize)]
struct Response {
    version: u32,
    #[serde(flatten)]
    artifact: Artifact,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Artifact {
    Svg {
        svg: String,
        fallback_png: Option<String>,
    },
    Png {
        png: String,
    },
    Native {
        width_pt: f32,
        height_pt: f32,
        elements: Vec<Primitive>,
    },
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Primitive {
    Shape {
        shape: ShapeKind,
        rect: [f32; 4],
        label: Option<String>,
        fill: Option<Color>,
        stroke: Option<Color>,
        #[serde(default)]
        bold: bool,
        font_size: Option<f32>,
    },
    Text {
        rect: [f32; 4],
        text: String,
        #[serde(default)]
        bold: bool,
        font_size: Option<f32>,
    },
    Connector {
        points: Vec<(f32, f32)>,
        label: Option<String>,
        label_at: Option<(f32, f32)>,
        arrow: Option<ArrowHead>,
        stroke: Option<Color>,
        #[serde(default)]
        dashed: bool,
    },
}

pub(super) fn decode(
    bytes: &[u8],
    request: &DiagramRequest<'_>,
) -> Result<RenderedDiagram, String> {
    let response = parse_response(bytes, request.version)?;
    match (response.artifact, request.output) {
        (
            Artifact::Native {
                width_pt,
                height_pt,
                elements,
            },
            DiagramOutputMode::Native | DiagramOutputMode::Auto,
        ) => decode_native(width_pt, height_pt, elements, request),
        (
            Artifact::Svg { svg, fallback_png },
            mode @ (DiagramOutputMode::Svg | DiagramOutputMode::Auto),
        ) => decode_svg(svg, fallback_png, mode),
        (Artifact::Png { png }, DiagramOutputMode::Auto) => Ok(RenderedDiagram {
            output: decode_png(&png)?,
            warning: Some("provider supplied a raster diagram".into()),
        }),
        (_, mode) => Err(format!("provider cannot supply output={mode:?}")),
    }
}

fn parse_response(bytes: &[u8], expected_version: u32) -> Result<Response, String> {
    let response: Response =
        serde_json::from_slice(bytes).map_err(|err| format!("invalid renderer response: {err}"))?;
    if response.version != expected_version {
        return Err(format!(
            "renderer response protocol version {} is unsupported",
            response.version
        ));
    }
    Ok(response)
}

fn plain(output: DiagramOutput) -> RenderedDiagram {
    RenderedDiagram {
        output,
        warning: None,
    }
}

fn decode_native(
    width_pt: f32,
    height_pt: f32,
    elements: Vec<Primitive>,
    request: &DiagramRequest<'_>,
) -> Result<RenderedDiagram, String> {
    if ![width_pt, height_pt]
        .into_iter()
        .all(|n| n.is_finite() && n > 0.0 && n <= MAX_VIEWPORT_PT)
        || elements.len() > MAX_NATIVE_ELEMENTS
    {
        return Err("invalid native viewport or too many diagram elements".into());
    }
    let ink = request.theme.resolve_color("text").unwrap_or(Color::BLACK);
    let elements = elements
        .into_iter()
        .map(|el| el.lower(width_pt, height_pt, ink))
        .collect::<Result<_, _>>()?;
    Ok(plain(DiagramOutput::Native {
        width: width_pt,
        height: height_pt,
        elements,
    }))
}

fn decode_svg(
    svg: String,
    fallback_png: Option<String>,
    mode: DiagramOutputMode,
) -> Result<RenderedDiagram, String> {
    match svg_image(svg) {
        Ok(output) => Ok(plain(output)),
        Err(err) if mode == DiagramOutputMode::Auto && fallback_png.is_some() => {
            Ok(RenderedDiagram {
                output: decode_png(fallback_png.as_deref().unwrap_or_default())?,
                warning: Some(format!(
                    "embedded provider PNG because vector output was unavailable: {err}"
                )),
            })
        }
        Err(err) => Err(err),
    }
}

fn decode_png(value: &str) -> Result<DiagramOutput, String> {
    let bytes = BASE64_STANDARD
        .decode(value)
        .map_err(|err| format!("invalid PNG base64: {err}"))?;
    png_image(&bytes)
}

/// The native viewport every lowered element must stay inside.
#[derive(Clone, Copy)]
struct Viewport {
    width: f32,
    height: f32,
}

impl Viewport {
    fn contains(self, (x, y): (f32, f32)) -> bool {
        (0.0..=self.width).contains(&x) && (0.0..=self.height).contains(&y)
    }
}

impl Primitive {
    fn lower(self, width: f32, height: f32, ink: Color) -> Result<DiagramElement, String> {
        let viewport = Viewport { width, height };
        let mut element = default_element(ink);
        let rect = self.apply_to(&mut element, viewport, ink)?;
        place_within(&mut element, rect, viewport)?;
        Ok(element)
    }

    /// Copy this primitive's content into `element` and return its bounding `[x, y, w, h]`.
    fn apply_to(
        self,
        element: &mut DiagramElement,
        viewport: Viewport,
        ink: Color,
    ) -> Result<[f32; 4], String> {
        match self {
            Self::Shape {
                shape,
                rect,
                label,
                fill,
                stroke,
                bold,
                font_size,
            } => {
                element.kind = DiagramElementKind::Shape { shape, label, bold };
                element.bg = fill;
                element.border = stroke;
                element.font_size = font_size.unwrap_or(element.font_size);
                Ok(rect)
            }
            Self::Text {
                rect,
                text,
                bold,
                font_size,
            } => {
                element.kind = DiagramElementKind::Shape {
                    shape: ShapeKind::Rect,
                    label: Some(text),
                    bold,
                };
                element.font_size = font_size.unwrap_or(element.font_size);
                Ok(rect)
            }
            Self::Connector {
                points,
                label,
                label_at,
                arrow,
                stroke,
                dashed,
            } => {
                validate_connector(&points, label_at, viewport)?;
                let bounds = bounding_rect(&points);
                element.kind = DiagramElementKind::Connector {
                    routing: if points.len() == 2 {
                        ConnectorRouting::Straight
                    } else {
                        ConnectorRouting::Elbow
                    },
                    arrow: arrow.unwrap_or(ArrowHead::End),
                    label,
                };
                element.connector_points = Some(endpoints(&points));
                element.connector_route = Some(ConnectorRoute { points, label_at });
                element.border = Some(stroke.unwrap_or(ink));
                element.dashed = dashed;
                Ok(bounds)
            }
        }
    }
}

fn default_element(ink: Color) -> DiagramElement {
    DiagramElement {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
        kind: DiagramElementKind::Box,
        bg: None,
        border: None,
        border_width: DEFAULT_BORDER_WIDTH_PT,
        dashed: false,
        text_color: ink,
        font_size: DEFAULT_FONT_SIZE_PT,
        connector_points: None,
        connector_route: None,
    }
}

fn validate_connector(
    points: &[(f32, f32)],
    label_at: Option<(f32, f32)>,
    viewport: Viewport,
) -> Result<(), String> {
    if !(2..=MAX_CONNECTOR_POINTS).contains(&points.len())
        || !points.iter().copied().all(|point| viewport.contains(point))
        || label_at.is_some_and(|point| !viewport.contains(point))
        || points.windows(2).any(|w| w[0] == w[1])
    {
        return Err(
            "connector needs distinct consecutive points and a label position inside its viewport"
                .into(),
        );
    }
    Ok(())
}

/// First and last point as `(start_x, start_y, end_x, end_y)`. Requires at least one point.
fn endpoints(points: &[(f32, f32)]) -> (f32, f32, f32, f32) {
    let (sx, sy) = points[0];
    let (tx, ty) = points[points.len() - 1];
    (sx, sy, tx, ty)
}

/// Bounding `[x, y, w, h]` of the points. Requires at least one point.
fn bounding_rect(points: &[(f32, f32)]) -> [f32; 4] {
    let (sx, sy) = points[0];
    let (x, y, right, bottom) = points
        .iter()
        .fold((sx, sy, sx, sy), |(x, y, r, b), &(px, py)| {
            (x.min(px), y.min(py), r.max(px), b.max(py))
        });
    [x, y, right - x, bottom - y]
}

fn place_within(
    element: &mut DiagramElement,
    [x, y, w, h]: [f32; 4],
    viewport: Viewport,
) -> Result<(), String> {
    if !viewport.contains((x, y))
        || w < 0.0
        || h < 0.0
        || !viewport.contains((x + w, y + h))
        || !FONT_SIZE_RANGE_PT.contains(&element.font_size)
    {
        return Err(
            "native element coordinates or font size are outside the supported range".into(),
        );
    }
    (element.x, element.y, element.width, element.height) = (x, y, w, h);
    Ok(())
}
