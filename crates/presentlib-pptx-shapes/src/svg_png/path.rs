//! SVG path parsing and point tokenization.

use super::{MAX_PATH_SUBPATHS, MAX_POLY_POINTS, Outline};

pub(super) fn parse_points(raw: &str) -> Vec<(f32, f32)> {
    let nums: Vec<f32> = raw
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f32>().ok().filter(|v| v.is_finite()))
        .take(MAX_POLY_POINTS * 2)
        .collect();
    nums.as_chunks::<2>()
        .0
        .iter()
        .map(|c| (c[0], c[1]))
        .collect()
}

/// Number of straight segments used to approximate each Bezier curve.
const CURVE_STEPS: usize = 6;
const ARC_STEPS: usize = 12;

/// Walks the tokens produced by [`tokenize_path`].
struct PathTokens<'a> {
    tokens: &'a [String],
    pos: usize,
}

impl PathTokens<'_> {
    /// The command letter at the cursor, if the next token is a lone letter.
    fn peek_command(&self) -> Option<char> {
        let tok = self.tokens.get(self.pos)?;
        let mut chars = tok.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) if c.is_ascii_alphabetic() => Some(c),
            _ => None,
        }
    }

    fn skip(&mut self) {
        self.pos += 1;
    }

    fn number(&mut self) -> Option<f32> {
        if self.peek_command().is_some() {
            return None;
        }
        let val = self
            .tokens
            .get(self.pos)?
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())?;
        self.pos += 1;
        Some(val)
    }

    fn pair(&mut self) -> Option<(f32, f32)> {
        let x = self.number()?;
        let y = self.number()?;
        Some((x, y))
    }
}

/// `p` offset by `base` when the command is relative (lower case), else `p` itself.
fn resolve(relative: bool, base: (f32, f32), p: (f32, f32)) -> (f32, f32) {
    if relative {
        (base.0 + p.0, base.1 + p.1)
    } else {
        p
    }
}

/// The subpaths collected so far plus the current point.
#[derive(Default)]
struct PathBuilder {
    subpaths: Vec<(Vec<(f32, f32)>, Outline)>,
    pts: Vec<(f32, f32)>,
    cur: (f32, f32),
    start: (f32, f32),
}

impl PathBuilder {
    fn flush(&mut self, outline: Outline) {
        if !self.pts.is_empty() && self.subpaths.len() < MAX_PATH_SUBPATHS {
            self.subpaths.push((std::mem::take(&mut self.pts), outline));
        } else {
            self.pts.clear();
        }
    }

    fn push_pt(&mut self, pt: (f32, f32)) {
        if self.pts.len() < MAX_POLY_POINTS {
            self.pts.push(pt);
        }
    }

    fn close(&mut self) {
        self.flush(Outline::Closed);
        self.cur = self.start;
    }

    fn finish(mut self) -> Vec<(Vec<(f32, f32)>, Outline)> {
        self.flush(Outline::Open);
        self.subpaths
    }

    /// Applies the command at the cursor. Returns the command that governs the
    /// following coordinates, or `None` when the arguments are incomplete.
    fn apply(&mut self, cmd: char, tokens: &mut PathTokens<'_>) -> Option<char> {
        let relative = cmd.is_ascii_lowercase();
        match cmd {
            'M' | 'm' => {
                self.flush(Outline::Open);
                let p = tokens.pair()?;
                self.cur = resolve(relative, self.cur, p);
                self.start = self.cur;
                self.push_pt(self.cur);
                return Some(if relative { 'l' } else { 'L' });
            }
            'L' | 'l' => {
                let p = tokens.pair()?;
                self.cur = resolve(relative, self.cur, p);
                self.push_pt(self.cur);
            }
            'H' | 'h' => {
                let x = tokens.number()?;
                self.cur.0 = if relative { self.cur.0 + x } else { x };
                self.push_pt(self.cur);
            }
            'V' | 'v' => {
                let y = tokens.number()?;
                self.cur.1 = if relative { self.cur.1 + y } else { y };
                self.push_pt(self.cur);
            }
            'Q' | 'q' => self.quadratic(relative, tokens)?,
            'C' | 'c' => self.cubic(relative, tokens)?,
            'A' | 'a' => self.arc(relative, tokens)?,
            _ => tokens.skip(),
        }
        Some(cmd)
    }

    fn quadratic(&mut self, relative: bool, tokens: &mut PathTokens<'_>) -> Option<()> {
        let control = tokens.pair()?;
        let end = tokens.pair()?;
        let p0 = self.cur;
        let p1 = resolve(relative, p0, control);
        let p2 = resolve(relative, p0, end);
        for s in 1..=CURVE_STEPS {
            let t = s as f32 / CURVE_STEPS as f32;
            let u = 1.0 - t;
            self.push_pt((
                u * u * p0.0 + 2.0 * u * t * p1.0 + t * t * p2.0,
                u * u * p0.1 + 2.0 * u * t * p1.1 + t * t * p2.1,
            ));
        }
        self.cur = p2;
        Some(())
    }

    fn cubic(&mut self, relative: bool, tokens: &mut PathTokens<'_>) -> Option<()> {
        let c1 = tokens.pair()?;
        let c2 = tokens.pair()?;
        let end = tokens.pair()?;
        let p0 = self.cur;
        let p1 = resolve(relative, p0, c1);
        let p2 = resolve(relative, p0, c2);
        let p3 = resolve(relative, p0, end);
        for s in 1..=CURVE_STEPS {
            let t = s as f32 / CURVE_STEPS as f32;
            let u = 1.0 - t;
            self.push_pt((
                u * u * u * p0.0
                    + 3.0 * u * u * t * p1.0
                    + 3.0 * u * t * t * p2.0
                    + t * t * t * p3.0,
                u * u * u * p0.1
                    + 3.0 * u * u * t * p1.1
                    + 3.0 * u * t * t * p2.1
                    + t * t * t * p3.1,
            ));
        }
        self.cur = p3;
        Some(())
    }

    fn arc(&mut self, relative: bool, tokens: &mut PathTokens<'_>) -> Option<()> {
        let mut rx = tokens.number()?.abs();
        let mut ry = tokens.number()?.abs();
        let rotation = tokens.number()?.to_radians();
        let large_arc = tokens.number()? != 0.0;
        let sweep = tokens.number()? != 0.0;
        let end = resolve(relative, self.cur, tokens.pair()?);
        let start = self.cur;
        if rx == 0.0 || ry == 0.0 || start == end {
            self.push_pt(end);
            self.cur = end;
            return Some(());
        }

        // SVG 1.1 endpoint-to-center conversion (F.6.6). Scaling undersized radii avoids
        // invalid square roots and preserves the authored endpoint.
        let (sin_phi, cos_phi) = rotation.sin_cos();
        let dx = (start.0 - end.0) * 0.5;
        let dy = (start.1 - end.1) * 0.5;
        let xp = cos_phi * dx + sin_phi * dy;
        let yp = -sin_phi * dx + cos_phi * dy;
        let lambda = xp * xp / (rx * rx) + yp * yp / (ry * ry);
        if lambda > 1.0 {
            let scale = lambda.sqrt();
            rx *= scale;
            ry *= scale;
        }
        let numerator = (rx * rx * ry * ry - rx * rx * yp * yp - ry * ry * xp * xp).max(0.0);
        let denominator = rx * rx * yp * yp + ry * ry * xp * xp;
        if denominator <= f32::EPSILON {
            self.push_pt(end);
            self.cur = end;
            return Some(());
        }
        let sign = if large_arc == sweep { -1.0 } else { 1.0 };
        let factor = sign * (numerator / denominator).sqrt();
        let cxp = factor * rx * yp / ry;
        let cyp = factor * -ry * xp / rx;
        let center = (
            cos_phi * cxp - sin_phi * cyp + (start.0 + end.0) * 0.5,
            sin_phi * cxp + cos_phi * cyp + (start.1 + end.1) * 0.5,
        );
        let vector_angle =
            |u: (f32, f32), v: (f32, f32)| u.0.mul_add(v.0, u.1 * v.1).atan2(u.0 * v.1 - u.1 * v.0);
        let u = ((xp - cxp) / rx, (yp - cyp) / ry);
        let v = ((-xp - cxp) / rx, (-yp - cyp) / ry);
        let theta = vector_angle((1.0, 0.0), u);
        let mut delta = vector_angle(u, v);
        if !sweep && delta > 0.0 {
            delta -= std::f32::consts::TAU;
        } else if sweep && delta < 0.0 {
            delta += std::f32::consts::TAU;
        }
        let steps = ((delta.abs() / std::f32::consts::TAU) * ARC_STEPS as f32)
            .ceil()
            .clamp(1.0, ARC_STEPS as f32) as usize;
        for step in 1..=steps {
            let angle = theta + delta * step as f32 / steps as f32;
            let (sin, cos) = angle.sin_cos();
            let point = (
                center.0 + cos_phi * rx * cos - sin_phi * ry * sin,
                center.1 + sin_phi * rx * cos + cos_phi * ry * sin,
            );
            if point.0.is_finite() && point.1.is_finite() {
                self.push_pt(point);
            }
        }
        // Preserve exact endpoint after approximation.
        if self.pts.last().is_some_and(|point| *point != end) {
            self.push_pt(end);
        }
        self.cur = end;
        Some(())
    }
}

pub(super) fn parse_path_subpaths(d: &str) -> Vec<(Vec<(f32, f32)>, Outline)> {
    let tokens = tokenize_path(d);
    let mut cursor = PathTokens {
        tokens: &tokens,
        pos: 0,
    };
    let mut path = PathBuilder::default();
    let mut cmd = ' ';

    while cursor.pos < tokens.len() {
        if let Some(letter) = cursor.peek_command() {
            cmd = letter;
            cursor.skip();
            if cmd == 'Z' || cmd == 'z' {
                path.close();
                continue;
            }
        }
        match path.apply(cmd, &mut cursor) {
            Some(next) => cmd = next,
            None => break,
        }
    }
    path.finish()
}

pub(super) fn tokenize_path(d: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in d.chars() {
        if ch.is_ascii_alphabetic() && ch != 'e' && ch != 'E' {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            out.push(ch.to_string());
        } else if ch == ',' || ch.is_ascii_whitespace() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else if ch == '-' && !cur.is_empty() && !cur.ends_with(['e', 'E']) {
            out.push(std::mem::take(&mut cur));
            cur.push(ch);
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}
