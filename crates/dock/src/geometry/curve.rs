//! CSS's cubic-bezier, solved as the extension's `cubicBezier`
//! (`stacks/grid-model.ts`) does.

/// The curve through (0, 0), (`x1`, `y1`), (`x2`, `y2`), (1, 1) at `t`
/// along x, clamped to [0, 1].
pub fn cubic(x1: f64, y1: f64, x2: f64, y2: f64, t: f64) -> f64 {
    if t.is_nan() || t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let at = |a: f64, b: f64, s: f64| {
        3.0 * a * s * (1.0 - s).powi(2) + 3.0 * b * s.powi(2) * (1.0 - s) + s.powi(3)
    };
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..40 {
        let mid = (lo + hi) / 2.0;
        if at(x1, x2, mid) < t {
            lo = mid
        } else {
            hi = mid
        }
    }
    at(y1, y2, (lo + hi) / 2.0)
}
