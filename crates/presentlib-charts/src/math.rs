//! Pure numeric helpers for chart rendering: axis scaling and trendline fitting.

use presentlib_ir::TrendlineKind;

/// Ordinary least squares fit `y = m * x + b`, returned as `(m, b)`.
fn ols_line(xs: &[f64], ys: &[f64]) -> (f64, f64) {
    let n = xs.len() as f64;
    if n < 2.0 {
        return (0.0, ys.first().copied().unwrap_or(0.0));
    }
    let sx: f64 = xs.iter().sum();
    let sy: f64 = ys.iter().sum();
    let sxx: f64 = xs.iter().map(|x| x * x).sum();
    let sxy: f64 = xs.iter().zip(ys).map(|(x, y)| x * y).sum();
    let denom = n * sxx - sx * sx;
    if denom.abs() < 1e-12 {
        return (0.0, sy / n);
    }
    let m = (n * sxy - sx * sy) / denom;
    let b = (sy - m * sx) / n;
    (m, b)
}

/// Least-squares polynomial coefficients (lowest degree first) via Gauss-Jordan elimination.
fn solve_poly(xs: &[f64], ys: &[f64], deg: usize) -> Vec<f64> {
    let k = (deg + 1).min(xs.len().max(1));
    let mut mat = vec![vec![0.0f64; k + 1]; k];
    for (r, row) in mat.iter_mut().enumerate() {
        for (c, cell) in row.iter_mut().take(k).enumerate() {
            *cell = xs.iter().map(|x| x.powi((r + c) as i32)).sum();
        }
        row[k] = xs.iter().zip(ys).map(|(x, y)| y * x.powi(r as i32)).sum();
    }
    for col in 0..k {
        let mut pivot = col;
        for r in (col + 1)..k {
            if mat[r][col].abs() > mat[pivot][col].abs() {
                pivot = r;
            }
        }
        mat.swap(col, pivot);
        let div = mat[col][col];
        if div.abs() < 1e-12 {
            continue;
        }
        for cell in &mut mat[col][col..=k] {
            *cell /= div;
        }
        for r in 0..k {
            if r != col {
                let factor = mat[r][col];
                let pivot_row = mat[col][col..=k].to_vec();
                for (dst, src) in mat[r][col..=k].iter_mut().zip(pivot_row) {
                    *dst -= factor * src;
                }
            }
        }
    }
    mat.into_iter().map(|row| row[k]).collect()
}

/// OLS fit of `ln(y)` against `x_transform(x)`, skipping points with non-positive `y`.
fn fit_ln_y(xs: &[f64], ys: &[f64], x_transform: impl Fn(f64) -> f64) -> (f64, f64) {
    let (px, py): (Vec<f64>, Vec<f64>) = xs
        .iter()
        .zip(ys)
        .filter(|(_, y)| **y > 0.0)
        .map(|(x, y)| (x_transform(*x), y.ln()))
        .unzip();
    ols_line(&px, &py)
}

fn regression_data(values: &[f32], x: Option<&[f32]>, kind: TrendlineKind) -> (Vec<f64>, Vec<f64>) {
    values
        .iter()
        .enumerate()
        .filter_map(|(index, &y)| {
            let x = x.map_or((index + 1) as f64, |values| f64::from(values[index]));
            let valid_x = x.is_finite()
                && (!matches!(kind, TrendlineKind::Logarithmic | TrendlineKind::Power) || x > 0.0);
            let valid_y = y.is_finite()
                && (!matches!(kind, TrendlineKind::Exponential | TrendlineKind::Power) || y > 0.0);
            (valid_x && valid_y).then_some((x, f64::from(y)))
        })
        .unzip()
}

/// Trendline coordinates, using zero-based category positions when numeric X is absent.
pub(crate) fn trendline_points(values: &[f32], kind: TrendlineKind) -> Vec<(f32, f32)> {
    fitted_points(values, None, kind)
}

pub(crate) fn fitted_points(
    values: &[f32],
    x: Option<&[f32]>,
    kind: TrendlineKind,
) -> Vec<(f32, f32)> {
    if let TrendlineKind::MovingAverage(period) = kind
        && x.is_none()
    {
        if values.len() < 2 {
            return Vec::new();
        }
        let period = (period as usize).max(2);
        let finite_or_zero = |value: f32| {
            if value.is_finite() {
                f64::from(value)
            } else {
                0.0
            }
        };
        let mut sum = 0.0;
        return values
            .iter()
            .enumerate()
            .map(|(index, &value)| {
                sum += finite_or_zero(value);
                if index >= period {
                    sum -= finite_or_zero(values[index - period]);
                }
                (index as f32, (sum / (index + 1).min(period) as f64) as f32)
            })
            .collect();
    }
    let (xs, ys) = regression_data(values, x, kind);
    if xs.len() < 2 {
        return Vec::new();
    }
    let position = |value: f64| (value - if x.is_none() { 1.0 } else { 0.0 }) as f32;
    if let TrendlineKind::MovingAverage(period) = kind {
        let period = (period as usize).max(2);
        let mut sum = 0.0;
        return xs
            .iter()
            .zip(&ys)
            .enumerate()
            .map(|(index, (&x, &y))| {
                sum += y;
                if index >= period {
                    sum -= ys[index - period];
                }
                let count = (index + 1).min(period);
                (position(x), (sum / count as f64) as f32)
            })
            .collect();
    }
    let min = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let max = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let Some(curve) = regression_curve(&xs, &ys, kind) else {
        return Vec::new();
    };
    let steps = if kind == TrendlineKind::Linear {
        2
    } else {
        xs.len() * 2
    };
    (0..steps)
        .filter_map(|step| {
            let x = min + step as f64 * (max - min) / (steps - 1) as f64;
            let y = curve(x) as f32;
            y.is_finite().then_some((position(x), y))
        })
        .collect()
}

fn regression_curve(
    xs: &[f64],
    ys: &[f64],
    kind: TrendlineKind,
) -> Option<Box<dyn Fn(f64) -> f64>> {
    Some(match kind {
        TrendlineKind::MovingAverage(_) => return None,
        TrendlineKind::Linear => {
            let (m, b) = ols_line(xs, ys);
            Box::new(move |x| m * x + b)
        }
        TrendlineKind::Exponential => {
            let (m, b) = fit_ln_y(xs, ys, |x| x);
            Box::new(move |x| b.exp() * (m * x).exp())
        }
        TrendlineKind::Logarithmic => {
            let lxs: Vec<f64> = xs.iter().map(|x| x.ln()).collect();
            let (m, b) = ols_line(&lxs, ys);
            Box::new(move |x| m * x.ln() + b)
        }
        TrendlineKind::Power => {
            let (m, b) = fit_ln_y(xs, ys, f64::ln);
            Box::new(move |x| b.exp() * x.powf(m))
        }
        TrendlineKind::Polynomial(deg) => {
            let coeffs = solve_poly(xs, ys, deg.clamp(2, 6) as usize);
            Box::new(move |x| {
                coeffs
                    .iter()
                    .rev()
                    .fold(0.0, |sum, coefficient| sum * x + coefficient)
            })
        }
    })
}

pub(crate) fn trendline_r2(values: &[f32], x: Option<&[f32]>, kind: TrendlineKind) -> Option<f64> {
    let logarithmic_y = matches!(kind, TrendlineKind::Exponential | TrendlineKind::Power);
    let (xs, ys) = regression_data(values, x, kind);
    if xs.len() < 2 {
        return None;
    }
    let curve = regression_curve(&xs, &ys, kind)?;
    let scale = |value: f64| if logarithmic_y { value.ln() } else { value };
    let mean = ys.iter().copied().map(scale).sum::<f64>() / ys.len() as f64;
    let total = ys.iter().map(|&y| (scale(y) - mean).powi(2)).sum::<f64>();
    let residual = xs
        .iter()
        .zip(&ys)
        .map(|(&x, &y)| (scale(y) - scale(curve(x))).powi(2))
        .sum::<f64>();
    (total > 0.0 && residual.is_finite()).then_some(1.0 - residual / total)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn ols_line_fits_a_perfect_line() {
        let (m, b) = ols_line(&[1.0, 2.0, 3.0, 4.0], &[3.0, 5.0, 7.0, 9.0]);
        assert!(approx(m, 2.0) && approx(b, 1.0), "got m={m} b={b}");
    }

    #[test]
    fn ols_line_with_one_point_is_flat() {
        assert_eq!(ols_line(&[1.0], &[4.0]), (0.0, 4.0));
    }

    #[test]
    fn solve_poly_recovers_exact_quadratic() {
        let xs = [1.0, 2.0, 3.0, 4.0, 5.0];
        let ys: Vec<f64> = xs.iter().map(|x| 1.0 + 2.0 * x + 3.0 * x * x).collect();
        let c = solve_poly(&xs, &ys, 2);
        assert!(
            approx(c[0], 1.0) && approx(c[1], 2.0) && approx(c[2], 3.0),
            "{c:?}"
        );
    }

    #[test]
    fn trendline_needs_two_points() {
        assert!(trendline_points(&[1.0], TrendlineKind::Linear).is_empty());
    }

    #[test]
    fn linear_trendline_spans_first_to_last_category() {
        let pts = trendline_points(&[3.0, 5.0, 7.0], TrendlineKind::Linear);
        assert_eq!(pts.len(), 2);
        assert_eq!(pts[0].0, 0.0);
        assert_eq!(pts[1].0, 2.0);
        assert!((pts[0].1 - 3.0).abs() < 1e-4);
    }

    #[test]
    fn moving_average_uses_trailing_window() {
        let pts = trendline_points(&[2.0, 4.0, 6.0], TrendlineKind::MovingAverage(2));
        assert_eq!(pts, vec![(0.0, 2.0), (1.0, 3.0), (2.0, 5.0)]);
    }

    #[test]
    fn large_moving_average_is_linear_and_ignores_non_finite() {
        let mut vals = vec![4.0_f32; 20_000];
        vals[10] = f32::NAN;
        let pts = trendline_points(&vals, TrendlineKind::MovingAverage(10_000));
        assert_eq!(pts.len(), 20_000);
        assert!(pts.iter().all(|(_, y)| y.is_finite()));
    }
}
