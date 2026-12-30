//! 2D affine transforms and the SVG `transform` attribute for the raster fallback generator.

/// The affine map `(x, y) -> (a x + c y + e, b x + d y + f)`, as in SVG's `matrix(a b c d e f)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Matrix {
    pub(super) a: f32,
    pub(super) b: f32,
    pub(super) c: f32,
    pub(super) d: f32,
    pub(super) e: f32,
    pub(super) f: f32,
}

impl Matrix {
    pub(super) const IDENTITY: Self = Self {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    fn scale(sx: f32, sy: f32) -> Self {
        Self {
            a: sx,
            d: sy,
            ..Self::IDENTITY
        }
    }

    pub(super) fn translate(tx: f32, ty: f32) -> Self {
        Self {
            e: tx,
            f: ty,
            ..Self::IDENTITY
        }
    }

    /// A uniform scale by `s` followed by a translation by `(tx, ty)`.
    pub(super) fn scale_then_translate(s: f32, tx: f32, ty: f32) -> Self {
        Self {
            e: tx,
            f: ty,
            ..Self::scale(s, s)
        }
    }

    /// `self` applied after `inner`: a point goes through `inner` first.
    pub(super) fn then_inner(self, inner: Self) -> Self {
        Self {
            a: self.a * inner.a + self.c * inner.b,
            b: self.b * inner.a + self.d * inner.b,
            c: self.a * inner.c + self.c * inner.d,
            d: self.b * inner.c + self.d * inner.d,
            e: self.a * inner.e + self.c * inner.f + self.e,
            f: self.b * inner.e + self.d * inner.f + self.f,
        }
    }

    pub(super) fn apply(self, (x, y): (f32, f32)) -> (f32, f32) {
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }

    pub(super) fn inverse_apply(self, (x, y): (f32, f32)) -> (f32, f32) {
        let det = self.a * self.d - self.b * self.c;
        if !det.is_finite() || det.abs() <= f32::EPSILON {
            return (0.0, 0.0);
        }
        let (x, y) = (x - self.e, y - self.f);
        (
            (self.d * x - self.c * y) / det,
            (-self.b * x + self.a * y) / det,
        )
    }

    /// Whether the map keeps axis-aligned rectangles axis-aligned (no rotation or skew).
    pub(super) fn is_axis_aligned(self) -> bool {
        self.b == 0.0 && self.c == 0.0
    }

    /// How much the map scales lengths on average: the square root of its area scale. Used for
    /// stroke widths, which SVG scales with the user space.
    pub(super) fn length_scale(self) -> f32 {
        (self.a * self.d - self.b * self.c).abs().sqrt()
    }
}

/// Parse an SVG `transform` list such as `translate(75 47) scale(0.02 -0.02)`. The functions
/// apply right to left, so the result is their product in the order written. Returns `None` for
/// a malformed list, which SVG treats as no transform.
pub(super) fn parse_transform(raw: &str) -> Option<Matrix> {
    let mut m = Matrix::IDENTITY;
    let mut rest = raw.trim();
    while !rest.is_empty() {
        let open = rest.find('(')?;
        let close = rest.find(')')?;
        if close < open {
            return None;
        }
        let name = rest[..open].trim_matches(|c: char| c.is_ascii_whitespace() || c == ',');
        let args: Vec<f32> = rest[open + 1..close]
            .split(|c: char| c.is_ascii_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .map(|s| s.parse::<f32>().ok().filter(|v| v.is_finite()))
            .collect::<Option<_>>()?;
        m = m.then_inner(function(name, &args)?);
        rest = rest[close + 1..].trim_start_matches(|c: char| c.is_ascii_whitespace() || c == ',');
    }
    Some(m)
}

/// One transform function by name, or `None` when the name or argument count is not SVG's.
fn function(name: &str, args: &[f32]) -> Option<Matrix> {
    let rotation = |deg: f32| {
        let (sin, cos) = deg.to_radians().sin_cos();
        Matrix {
            a: cos,
            b: sin,
            c: -sin,
            d: cos,
            ..Matrix::IDENTITY
        }
    };
    let skew = |deg: f32| deg.to_radians().tan();
    Some(match (name, args) {
        ("matrix", &[a, b, c, d, e, f]) => Matrix { a, b, c, d, e, f },
        ("translate", &[tx]) => Matrix::translate(tx, 0.0),
        ("translate", &[tx, ty]) => Matrix::translate(tx, ty),
        ("scale", &[s]) => Matrix::scale(s, s),
        ("scale", &[sx, sy]) => Matrix::scale(sx, sy),
        ("rotate", &[deg]) => rotation(deg),
        ("rotate", &[deg, cx, cy]) => Matrix::translate(cx, cy)
            .then_inner(rotation(deg))
            .then_inner(Matrix::translate(-cx, -cy)),
        ("skewX", &[deg]) => Matrix {
            c: skew(deg),
            ..Matrix::IDENTITY
        },
        ("skewY", &[deg]) => Matrix {
            b: skew(deg),
            ..Matrix::IDENTITY
        },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transform_lists_compose_in_the_order_written() {
        let m = parse_transform("translate(75 47) scale(0.5 -0.5)").expect("parses");
        // A point is scaled first, then moved.
        assert_eq!(m.apply((10.0, 10.0)), (80.0, 42.0));
        let rotated = parse_transform("rotate(90, 10 10)").expect("parses");
        let (x, y) = rotated.apply((20.0, 10.0));
        assert!(
            (x - 10.0).abs() < 1e-4 && (y - 20.0).abs() < 1e-4,
            "{x} {y}"
        );
        assert_eq!(parse_transform("scale(2"), None);
        assert_eq!(parse_transform("spin(3)"), None);
        assert_eq!(parse_transform("translate(1e40 0)"), None);
    }
}
