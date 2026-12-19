//! Sample rate conversion by a rational factor.

use std::f64::consts::PI;

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// Modified Bessel function of the first kind and order zero.
fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term, mut k) = (1.0, 1.0, 1.0);
    while term > sum * 1e-17 {
        term *= (x / (2.0 * k)).powi(2);
        sum += term;
        k += 1.0;
    }
    sum
}

/// Lowpass filter for a polyphase conversion by `up / down`.
///
/// A windowed sinc (Kaiser, β = 5) reaching over 10 zero crossings to either
/// side, the default of `scipy.signal.resample_poly`.
fn lowpass(up: usize, down: usize) -> Vec<f64> {
    const BETA: f64 = 5.0;
    let half = 10 * up.max(down);
    let cutoff = 1.0 / up.max(down) as f64;
    let mut taps: Vec<f64> = (0..=2 * half)
        .map(|n| {
            let m = n as f64 - half as f64;
            let x = PI * cutoff * m;
            let sinc = if m == 0.0 { 1.0 } else { x.sin() / x };
            let window = bessel_i0(BETA * (1.0 - (m / half as f64).powi(2)).max(0.0).sqrt());
            sinc * window
        })
        .collect();
    let gain = up as f64 / taps.iter().sum::<f64>();
    taps.iter_mut().for_each(|t| *t *= gain);
    taps
}

/// Convert `samples` from sample rate `from` to sample rate `to`.
///
/// Gives the same result as `scipy.signal.resample_poly`.
pub(crate) fn resample(samples: &[f64], from: usize, to: usize) -> Vec<f64> {
    let common = gcd(from, to);
    let (up, down) = (to / common, from / common);
    if up == down {
        return samples.to_vec();
    }
    let taps = lowpass(up, down);
    let half = taps.len() / 2;
    let div_ceil = |a: usize, b: usize| (a + b - 1) / b;
    (0..div_ceil(samples.len() * up, down))
        .map(|k| {
            // Output k is centered on input k * down / up. Input i is weighted
            // by the tap half + k * down - i * up.
            let center = half + k * down;
            let first = div_ceil(center.saturating_sub(taps.len() - 1), up);
            let last = (center / up).min(samples.len() - 1);
            (first..=last)
                .map(|i| samples[i] * taps[center - i * up])
                .sum()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(frequency: f64, rate: usize, n: usize) -> Vec<f64> {
        let step = 2.0 * PI * frequency / rate as f64;
        (0..n).map(|i| (i as f64 * step).sin()).collect()
    }

    #[test]
    fn keeps_frequency_level_and_duration() {
        for (from, to) in [
            (22050, 44100),
            (48000, 44100),
            (44100, 48000),
            (8000, 44100),
        ] {
            let converted = resample(&sine(440.0, from, from), from, to);
            assert_eq!(converted.len(), to);
            let expected = sine(440.0, to, to);
            // The edges differ: there the filter sees silence outside the signal
            for i in to / 10..to * 9 / 10 {
                assert!(
                    (converted[i] - expected[i]).abs() < 2e-3,
                    "{}->{}",
                    from,
                    to
                );
            }
        }
    }

    #[test]
    fn removes_frequencies_the_target_rate_cannot_represent() {
        let converted = resample(&sine(15000.0, 48000, 48000), 48000, 22050);
        let peak = converted[500..21500]
            .iter()
            .fold(0.0f64, |m, s| m.max(s.abs()));
        assert!(peak < 0.01, "{}", peak);
    }

    #[test]
    fn handles_trivial_input() {
        assert!(resample(&[], 48000, 44100).is_empty());
        assert_eq!(resample(&[0.5], 44100, 44100), [0.5]);
        assert_eq!(resample(&[0.5], 48000, 24000).len(), 1);
    }
}
