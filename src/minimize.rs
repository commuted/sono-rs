//! Quasi-Newton minimization of smooth functions.

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// Minimize `f`, which returns value and gradient, starting from `x`.
///
/// BFGS with a bisection line search for the weak Wolfe conditions. Stops when
/// the relative improvement of a step falls below `ftol`, the criterion of
/// SciPy's L-BFGS-B.
pub(crate) fn bfgs(
    f: impl Fn(&[f64]) -> (f64, Vec<f64>),
    mut x: Vec<f64>,
    max_iterations: usize,
    ftol: f64,
) -> Vec<f64> {
    const SUFFICIENT_DECREASE: f64 = 1e-3;
    const CURVATURE: f64 = 0.9;

    let n = x.len();
    if n == 0 {
        return x;
    }
    let (mut value, mut gradient) = f(&x);
    // Approximate inverse Hessian, scaled so that the first step has length 1
    let norm = dot(&gradient, &gradient).sqrt();
    if norm < 1e-12 {
        return x;
    }
    let mut inverse = vec![vec![0.0; n]; n];
    for (i, row) in inverse.iter_mut().enumerate() {
        row[i] = 1.0 / norm;
    }

    for iteration in 0..max_iterations {
        let direction: Vec<f64> = inverse.iter().map(|row| -dot(row, &gradient)).collect();
        let slope = dot(&direction, &gradient);
        if slope >= 0.0 {
            break;
        }

        let (mut low, mut high, mut step) = (0.0, f64::INFINITY, 1.0);
        let mut accepted = None;
        for _ in 0..50 {
            let next: Vec<f64> = x
                .iter()
                .zip(&direction)
                .map(|(x, d)| x + step * d)
                .collect();
            let (next_value, next_gradient) = f(&next);
            let decreased = next_value <= value + SUFFICIENT_DECREASE * step * slope;
            let flat_enough = dot(&direction, &next_gradient) >= CURVATURE * slope;
            if decreased {
                accepted = Some((next, next_value, next_gradient));
                if flat_enough {
                    break;
                }
                low = step;
            } else {
                high = step;
            }
            step = if high.is_finite() {
                (low + high) / 2.0
            } else {
                2.0 * low
            };
        }
        let Some((next, next_value, next_gradient)) = accepted else {
            break;
        };

        let s: Vec<f64> = next.iter().zip(&x).map(|(a, b)| a - b).collect();
        let y: Vec<f64> = next_gradient
            .iter()
            .zip(&gradient)
            .map(|(a, b)| a - b)
            .collect();
        let improvement = value - next_value;
        let magnitude = value.abs().max(next_value.abs()).max(1.0);
        (x, value, gradient) = (next, next_value, next_gradient);
        if improvement <= ftol * magnitude {
            break;
        }

        let sy = dot(&s, &y);
        if sy <= 0.0 {
            continue;
        }
        if iteration == 0 {
            // Now that the curvature is known, use it as the initial scale
            for (i, row) in inverse.iter_mut().enumerate() {
                row[i] = sy / dot(&y, &y);
            }
        }
        // H += (sy + yHy) ss' / sy² - (Hy s' + s y'H) / sy
        let hy: Vec<f64> = inverse.iter().map(|row| dot(row, &y)).collect();
        let factor = (sy + dot(&y, &hy)) / (sy * sy);
        for (i, row) in inverse.iter_mut().enumerate() {
            for (j, h) in row.iter_mut().enumerate() {
                *h += factor * s[i] * s[j] - (hy[i] * s[j] + s[i] * hy[j]) / sy;
            }
        }
    }
    x
}

#[cfg(test)]
mod tests {
    use super::bfgs;

    #[test]
    fn finds_minimum_of_rosenbrock() {
        let rosenbrock = |p: &[f64]| {
            let (x, y) = (p[0], p[1]);
            let (a, b) = (1.0 - x, y - x * x);
            (
                a * a + 100.0 * b * b,
                vec![-2.0 * a - 400.0 * x * b, 200.0 * b],
            )
        };
        let x = bfgs(rosenbrock, vec![-1.2, 1.0], 500, 1e-12);
        assert!(
            (x[0] - 1.0).abs() < 1e-4 && (x[1] - 1.0).abs() < 1e-4,
            "{:?}",
            x
        );
    }
}
