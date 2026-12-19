//! Start phases for which a chord starts at zero with zero slope.
//!
//! Any step in value or slope at the start of a sound spreads over the whole
//! spectrum and is heard as a click.
//!
//! The oscillators are collected into groups that are solved separately. Sums
//! only need their total to start at zero, so their oscillators share a group.
//! Products (MultiplyElements, and the `a * b` term of MixElements) start at
//! zero with zero slope if their factors do, so each input gets a group of its
//! own.

use crate::minimize;
use serde_json::Value;
use std::f64::consts::PI;

/// An oscillator and its gain from the oscillator to the output.
pub(crate) struct Oscillator {
    pub name: String,
    pub frequency: f64,
    pub gain: f64,
}

pub(crate) type Group = Vec<Oscillator>;

/// Groups whose slopes add up in the output.
type Pool = Vec<Group>;

fn collect(dump: &Value, gain: f64, pools: &mut Vec<Pool>, (mut pool, mut group): (usize, usize)) {
    let gain = gain * dump["get_scale"].as_f64().unwrap_or(1.0);
    let kind = dump["get_type"].as_str().unwrap_or_default();
    if kind == "SoundElement" {
        pools[pool][group].push(Oscillator {
            name: dump["get_name"].as_str().unwrap_or_default().to_string(),
            frequency: dump["get_frequency"].as_f64().unwrap_or(0.0),
            gain,
        });
    }
    for key in ["a", "b"] {
        if !dump[key].is_object() {
            continue;
        }
        if kind == "MultiplyElements" {
            pools.push(vec![Vec::new()]);
            (pool, group) = (pools.len() - 1, 0);
        } else if kind == "MixElements" {
            pools[pool].push(Vec::new());
            group = pools[pool].len() - 1;
        }
        collect(&dump[key], gain, pools, (pool, group));
    }
}

/// Values and slopes of a group: the gains, and the gains times frequency, each
/// normalized to a total of 1.
fn normalized(group: &Group) -> (Vec<f64>, Vec<f64>) {
    let normalize = |x: Vec<f64>| {
        let sum: f64 = x.iter().map(|x| x.abs()).sum();
        let sum = if sum == 0.0 { 1.0 } else { sum };
        x.into_iter().map(|x| x / sum).collect::<Vec<_>>()
    };
    (
        normalize(group.iter().map(|o| o.gain).collect()),
        normalize(group.iter().map(|o| o.gain * o.frequency).collect()),
    )
}

/// Start value and slope of the summed signal.
fn start(values: &[f64], slopes: &[f64], phases: &[f64]) -> (f64, f64) {
    (
        values.iter().zip(phases).map(|(v, p)| v * p.sin()).sum(),
        slopes.iter().zip(phases).map(|(s, p)| s * p.cos()).sum(),
    )
}

/// Adjust phases until value and slope of the summed signal are zero.
///
/// Takes damped Newton steps of minimum length, so the result stays close to
/// the given phases. Returns `None` if no solution was found.
fn solve_zero_start(values: &[f64], slopes: &[f64], mut phases: Vec<f64>) -> Option<Vec<f64>> {
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();

    let (mut r1, mut r2) = start(values, slopes, &phases);
    for _ in 0..100 {
        let error = r1 * r1 + r2 * r2;
        if error < 1e-26 {
            return Some(phases);
        }
        let j1: Vec<f64> = values
            .iter()
            .zip(&phases)
            .map(|(v, p)| v * p.cos())
            .collect();
        let j2: Vec<f64> = slopes
            .iter()
            .zip(&phases)
            .map(|(s, p)| -s * p.sin())
            .collect();
        let damping = 1e-3 * error + 1e-15;
        let a11 = dot(&j1, &j1) + damping;
        let a12 = dot(&j1, &j2);
        let a22 = dot(&j2, &j2) + damping;
        let det = a11 * a22 - a12 * a12;
        let y1 = (a22 * r1 - a12 * r2) / det;
        let y2 = (a11 * r2 - a12 * r1) / det;
        let step: Vec<f64> = j1
            .iter()
            .zip(&j2)
            .map(|(a, b)| -(a * y1 + b * y2))
            .collect();

        // At most half a radian, where the linearization is still useful
        let longest = step.iter().fold(1e-300f64, |m, d| m.max(d.abs()));
        let mut size = (0.5 / longest).min(1.0);
        let mut improved = false;
        for _ in 0..30 {
            let trial: Vec<f64> = phases
                .iter()
                .zip(&step)
                .map(|(p, d)| p + size * d)
                .collect();
            let (t1, t2) = start(values, slopes, &trial);
            if t1 * t1 + t2 * t2 < error {
                (phases, r1, r2) = (trial, t1, t2);
                improved = true;
                break;
            }
            size /= 2.0;
        }
        if !improved {
            return None;
        }
    }
    None
}

/// Different phases for which a group starts at zero with zero slope.
fn zero_start_solutions(group: &Group) -> impl Iterator<Item = Vec<f64>> {
    let n = group.len();
    let (values, slopes) = normalized(group);
    (0..8).filter_map(move |attempt| {
        // Evenly spread phases, then ever different arrangements of them
        let spread = (0..n)
            .map(|i| 2.0 * PI * (i * (attempt + 1)) as f64 / n as f64 + attempt as f64)
            .collect();
        solve_zero_start(&values, &slopes, spread)
    })
}

/// Phases for which a group starts at zero with minimal slope.
pub(crate) fn zero_start(group: &Group) -> Vec<f64> {
    if let Some(phases) = zero_start_solutions(group).next() {
        return phases;
    }
    let n = group.len();
    let (_, slopes) = normalized(group);
    // One oscillator outweighs all others together. Starting it at zero and the
    // others in the opposite direction gives the smallest slope.
    let mut largest = 0;
    for i in 1..n {
        if slopes[i].abs() > slopes[largest].abs() {
            largest = i;
        }
    }
    (0..n)
        .map(|i| {
            if (i == largest) == (slopes[i] >= 0.0) {
                0.0
            } else {
                PI
            }
        })
        .collect()
}

/// Like [`zero_start`], but with the smoothest start found.
pub(crate) fn smooth_start(group: &Group) -> Vec<f64> {
    // Steps of 1/16 ms over 2 ms
    const STEPS: usize = 32;
    const STEP: f64 = 0.002 / STEPS as f64;
    // All terms of the cost are fractions of the largest possible value or
    // slope, so the weight means what it says: the start comes first.
    const START_WEIGHT: f64 = 100.0;

    let (values, slopes) = normalized(group);

    // Derivative energy over the first 2 ms, and its gradient
    let energy = |phases: &[f64]| {
        let mut cost = 0.0;
        let mut gradient = vec![0.0; phases.len()];
        for k in 1..=STEPS {
            let t = k as f64 * STEP;
            let angle = |j: usize| 2.0 * PI * group[j].frequency * t + phases[j];
            let derivative: f64 = (0..phases.len()).map(|j| slopes[j] * angle(j).cos()).sum();
            cost += derivative * derivative / STEPS as f64;
            for (j, g) in gradient.iter_mut().enumerate() {
                *g -= 2.0 * derivative * slopes[j] * angle(j).sin() / STEPS as f64;
            }
        }
        (cost, gradient)
    };
    let objective = |phases: &[f64]| {
        let (mut cost, mut gradient) = energy(phases);
        let (value, slope) = start(&values, &slopes, phases);
        cost += START_WEIGHT * (value * value + slope * slope);
        for (j, g) in gradient.iter_mut().enumerate() {
            let p = phases[j];
            *g += 2.0 * START_WEIGHT * (value * values[j] * p.cos() - slope * slopes[j] * p.sin());
        }
        (cost, gradient)
    };

    // There are several local minima, so try different starting points
    let candidates = zero_start_solutions(group).flat_map(|initial| {
        let optimum = minimize::bfgs(objective, initial.clone(), 500, 1e-10);
        // The optimum trades a little of the zero start for smoothness; take
        // that back.
        let smooth = solve_zero_start(&values, &slopes, optimum);
        std::iter::once(initial).chain(smooth)
    });
    candidates
        .min_by(|a, b| energy(a).0.total_cmp(&energy(b).0))
        .unwrap_or_else(|| zero_start(group))
}

/// Start phases, in (-π, π], of all SoundElements in `dump`, as computed by
/// `solve` for each group.
pub(crate) fn align(dump: &Value, solve: impl Fn(&Group) -> Vec<f64>) -> Vec<(String, f64)> {
    let mut pools = vec![vec![Vec::new()]];
    collect(dump, 1.0, &mut pools, (0, 0));

    let mut aligned = Vec::new();
    for pool in &pools {
        let mut solved: Vec<(&Group, Vec<f64>, f64)> = pool
            .iter()
            .filter(|group| !group.is_empty())
            .map(|group| {
                let phases = solve(group);
                let slopes = group.iter().zip(&phases);
                let slope = slopes.map(|(o, p)| o.gain * o.frequency * p.cos()).sum();
                (group, phases, slope)
            })
            .collect();
        // Slopes that could not be brought to zero may cancel each other:
        // inverting a group leaves its start value at zero.
        solved.sort_by(|a, b| b.2.abs().total_cmp(&a.2.abs()));
        let mut total = 0.0;
        for (group, phases, slope) in solved {
            let invert = total * slope > 0.0;
            total += if invert { -slope } else { slope };
            for (oscillator, phase) in group.iter().zip(phases) {
                let phase = if invert { phase + PI } else { phase };
                let mut phase = (phase + PI).rem_euclid(2.0 * PI) - PI;
                if phase < 1e-9 - PI {
                    phase += 2.0 * PI; // not -π or π depending on rounding
                }
                aligned.push((oscillator.name.clone(), phase));
            }
        }
    }
    aligned
}
