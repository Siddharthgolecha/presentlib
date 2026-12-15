//! The shared, absolute SVG representation of a path authored in CSS pixels.

use std::fmt::Write;

use svgtypes::{PathParser, PathSegment, SimplePathSegment, SimplifyingPathParser};

const MAX_SEGMENTS: usize = 4096;
const MAX_COORDINATE: f64 = 1_000_000.0;

#[derive(Debug, Clone)]
pub struct MotionPath(Vec<SimplePathSegment>);

impl MotionPath {
    pub fn parse(d: &str) -> Option<Self> {
        // Bound the inputs to arc subdivision before the simplifying iterator
        // can expand an individual segment.
        for (index, segment) in PathParser::from(d).enumerate() {
            if index >= MAX_SEGMENTS || !bounded(segment.ok()?) {
                return None;
            }
        }
        let segments = SimplifyingPathParser::from(d)
            .take(MAX_SEGMENTS + 1)
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        if segments.len() > MAX_SEGMENTS
            || !matches!(segments.first(), Some(SimplePathSegment::MoveTo { .. }))
            || !segments.iter().any(|segment| {
                matches!(
                    segment,
                    SimplePathSegment::LineTo { .. }
                        | SimplePathSegment::CurveTo { .. }
                        | SimplePathSegment::Quadratic { .. }
                )
            })
        {
            return None;
        }
        Some(Self(segments))
    }

    pub fn native(&self, width_pt: f32, height_pt: f32) -> String {
        self.format(0.75 / f64::from(width_pt), 0.75 / f64::from(height_pt)) + " E"
    }

    pub fn svg_points(&self) -> String {
        self.format(0.75, 0.75)
    }

    pub fn svg_pixels(&self) -> String {
        self.format(1.0, 1.0)
    }

    pub fn reversed(&self) -> Self {
        use SimplePathSegment::*;
        let mut subpaths = Vec::new();
        let mut edges = Vec::new();
        let mut current = (0.0, 0.0);
        let mut start = current;
        let finish = |subpaths: &mut Vec<_>, edges: &mut Vec<_>, (x, y), closed| {
            if !edges.is_empty() {
                edges.push(MoveTo { x, y });
                subpaths.push((std::mem::take(edges), closed));
            }
        };
        for segment in &self.0 {
            let (px, py) = current;
            match *segment {
                MoveTo { x, y } => {
                    finish(&mut subpaths, &mut edges, current, false);
                    current = (x, y);
                    start = current;
                }
                LineTo { x, y } => {
                    edges.push(LineTo { x: px, y: py });
                    current = (x, y);
                }
                CurveTo {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                } => {
                    edges.push(CurveTo {
                        x1: x2,
                        y1: y2,
                        x2: x1,
                        y2: y1,
                        x: px,
                        y: py,
                    });
                    current = (x, y);
                }
                Quadratic { x1, y1, x, y } => {
                    edges.push(Quadratic {
                        x1,
                        y1,
                        x: px,
                        y: py,
                    });
                    current = (x, y);
                }
                ClosePath => {
                    if !edges.is_empty() && current != start {
                        edges.push(LineTo { x: px, y: py });
                    }
                    finish(&mut subpaths, &mut edges, start, true);
                    current = start;
                }
            }
        }
        finish(&mut subpaths, &mut edges, current, false);
        let mut segments = Vec::new();
        for (edges, closed) in subpaths.into_iter().rev() {
            segments.extend(edges.into_iter().rev());
            if closed {
                segments.push(ClosePath);
            }
        }
        Self(segments)
    }

    /// Reconstruct the authored pixel units from the layout-relative PowerPoint path.
    pub fn from_native(d: &str, width_pt: f32, height_pt: f32) -> Option<Self> {
        let d = d.trim_end().trim_end_matches(['E', 'e']).trim_end();
        let units = Self::parse(d)?;
        Self::parse(&units.format(f64::from(width_pt) / 0.75, f64::from(height_pt) / 0.75))
    }

    fn format(&self, sx: f64, sy: f64) -> String {
        use SimplePathSegment::*;
        let mut out = String::new();
        let mut current = (0.0, 0.0);
        let mut start = current;
        for segment in &self.0 {
            if !out.is_empty() {
                out.push(' ');
            }
            match *segment {
                MoveTo { x, y } => {
                    let _ = write!(out, "M {:.10} {:.10}", x * sx, y * sy);
                    current = (x, y);
                    start = current;
                }
                LineTo { x, y } => {
                    let _ = write!(out, "L {:.10} {:.10}", x * sx, y * sy);
                    current = (x, y);
                }
                CurveTo {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                } => {
                    cubic(&mut out, [x1, y1, x2, y2, x, y], sx, sy);
                    current = (x, y);
                }
                Quadratic { x1, y1, x, y } => {
                    let (cx, cy) = current;
                    let c1 = (cx + (x1 - cx) * 2.0 / 3.0, cy + (y1 - cy) * 2.0 / 3.0);
                    let c2 = (x + (x1 - x) * 2.0 / 3.0, y + (y1 - y) * 2.0 / 3.0);
                    cubic(&mut out, [c1.0, c1.1, c2.0, c2.1, x, y], sx, sy);
                    current = (x, y);
                }
                ClosePath => {
                    out.push('Z');
                    current = start;
                }
            }
        }
        out
    }
}

fn bounded(segment: PathSegment) -> bool {
    use PathSegment::*;
    let values: &[f64] = match segment {
        MoveTo { x, y, .. } | LineTo { x, y, .. } | SmoothQuadratic { x, y, .. } => &[x, y],
        HorizontalLineTo { x, .. } => &[x],
        VerticalLineTo { y, .. } => &[y],
        CurveTo {
            x1,
            y1,
            x2,
            y2,
            x,
            y,
            ..
        } => &[x1, y1, x2, y2, x, y],
        SmoothCurveTo { x2, y2, x, y, .. } => &[x2, y2, x, y],
        Quadratic { x1, y1, x, y, .. } => &[x1, y1, x, y],
        EllipticalArc {
            rx,
            ry,
            x_axis_rotation,
            x,
            y,
            ..
        } => &[rx, ry, x_axis_rotation, x, y],
        ClosePath { .. } => &[],
    };
    values.iter().all(|value| value.abs() <= MAX_COORDINATE)
}

fn cubic(out: &mut String, [x1, y1, x2, y2, x, y]: [f64; 6], sx: f64, sy: f64) {
    let _ = write!(
        out,
        "C {:.10} {:.10} {:.10} {:.10} {:.10} {:.10}",
        x1 * sx,
        y1 * sy,
        x2 * sx,
        y2 * sy,
        x * sx,
        y * sy
    );
}
