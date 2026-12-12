//! Pure numeric helpers for chart rendering: axis scaling and trendline fitting.

use presentlib_ir::{AxisScale, ChartAxis, TrendlineKind};

/// Map `v` onto `0.0..=1.0` along an axis, honouring logarithmic scaling.
pub(crate) fn map_axis_ratio(v: f32, max_val: f32, axis: Option<&ChartAxis>) -> f32 {
    if let Some(ax) = axis
        && ax.scale == AxisScale::Log
    {
        let base = ax.log_base.unwrap_or(10.0).max(1.01);
        let min_v = ax.min.unwrap_or(1.0).max(1e-4);
        let max_v = ax.max.unwrap_or(max_val).max(min_v * base);
        let lv = v.max(min_v).log(base);
        let lmin = min_v.log(base);
        let lmax = max_v.log(base);
        return ((lv - lmin) / (lmax - lmin).max(1e-4)).clamp(0.0, 1.0);
    }
    (v / max_val.max(1e-4)).clamp(0.0, 1.0)
}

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

/// Sample `curve` at `2 * n` evenly spaced category positions spanning `0..=n - 1`.
///
/// `curve` receives the 1-based x position and returns the trendline value.
fn sample_curve(n: usize, curve: impl Fn(f64) -> f64) -> Vec<(f32, f32)> {
    (0..n * 2)
        .map(|step| {
            let idx = (step as f64) * (n - 1) as f64 / ((n * 2 - 1) as f64);
            (idx as f32, curve(idx + 1.0) as f32)
        })
        .collect()
}

/// Points `(category_index, value)` of a trendline over `values`.
pub(crate) fn trendline_points(values: &[f32], kind: TrendlineKind) -> Vec<(f32, f32)> {
    let n = values.len();
    if n < 2 {
        return Vec::new();
    }
    let xs: Vec<f64> = (1..=n).map(|i| i as f64).collect();
    let ys: Vec<f64> = values.iter().map(|&v| v as f64).collect();
    match kind {
        TrendlineKind::MovingAverage(period) => {
            let p = (period as usize).max(2);
            (0..n)
                .map(|i| {
                    let start = (i + 1).saturating_sub(p);
                    let slice = &values[start..=i];
                    let avg = slice.iter().sum::<f32>() / slice.len() as f32;
                    (i as f32, avg)
                })
                .collect()
        }
        TrendlineKind::Linear => {
            let (m, b) = ols_line(&xs, &ys);
            vec![
                (0.0, (m + b) as f32),
                ((n - 1) as f32, (m * n as f64 + b) as f32),
            ]
        }
        TrendlineKind::Exponential => {
            let (m, b) = fit_ln_y(&xs, &ys, |x| x);
            sample_curve(n, |x| b.exp() * (m * x).exp())
        }
        TrendlineKind::Logarithmic => {
            let lxs: Vec<f64> = xs.iter().map(|x| x.ln()).collect();
            let (m, b) = ols_line(&lxs, &ys);
            sample_curve(n, |x| m * x.ln() + b)
        }
        TrendlineKind::Power => {
            let (m, b) = fit_ln_y(&xs, &ys, f64::ln);
            sample_curve(n, |x| b.exp() * x.powf(m))
        }
        TrendlineKind::Polynomial(deg) => {
            let coeffs = solve_poly(&xs, &ys, deg.clamp(2, 6) as usize);
            sample_curve(n, |x| {
                coeffs
                    .iter()
                    .enumerate()
                    .map(|(p, c)| c * x.powi(p as i32))
                    .sum()
            })
        }
    }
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
    fn linear_axis_ratio_is_clamped() {
        assert_eq!(map_axis_ratio(50.0, 100.0, None), 0.5);
        assert_eq!(map_axis_ratio(500.0, 100.0, None), 1.0);
    }
}
