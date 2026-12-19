//! Envelope helpers that keep note starts and restarts free of clicks.

use serde_json::Value;
use std::f64::consts::PI;

/// Length in seconds of the fade-in at note start, and of the crossfade when a
/// note that is still sounding is restarted.
pub(crate) const ATTACK: f64 = 0.002;

/// Gain of the fade-in, a raised cosine from 0 to 1.
///
/// `progress` is the position in the fade; 1.0 and above is after its end.
pub(crate) fn fade_in(progress: f64) -> f64 {
    if progress >= 1.0 {
        1.0
    } else {
        0.5 - 0.5 * (PI * progress).cos()
    }
}

/// Render the fading end of a sound that is about to be restarted.
///
/// `sample` produces the next sample of the old sound, which was playing at
/// `level`. The gain is the complement of [`fade_in`], so that mixing the tail
/// into the restarted sound is a crossfade, which is never louder than the
/// louder of the two. The tail is in reverse order, to be consumed by `pop()`.
pub(crate) fn render_tail(
    mut sample: impl FnMut() -> f64,
    attack_samples: f64,
    level: f64,
) -> Vec<f64> {
    let count = attack_samples.ceil() as usize;
    let mut tail: Vec<f64> = (1..count)
        .map(|k| sample() * level * (1.0 - fade_in(k as f64 / attack_samples)))
        .collect();
    tail.reverse();
    tail
}

/// Sample rate of the first element in a dump that has one.
pub(crate) fn find_sample_rate(dump: &Value) -> Option<f64> {
    if let Some(rate) = dump.get("get_sample_rate") {
        return rate.as_f64();
    }
    ["a", "b", "source", "carrier"]
        .iter()
        .find_map(|key| dump.get(key).and_then(find_sample_rate))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tail_complements_fade_in() {
        let mut tail = render_tail(|| 1.0, 88.2, 1.0);
        assert_eq!(tail.len(), 88);
        for k in 1..=88 {
            let sum = tail.pop().unwrap() + fade_in(k as f64 / 88.2);
            assert!((sum - 1.0).abs() < 1e-12);
        }
        assert!(render_tail(|| 1.0, 0.5, 1.0).is_empty());
    }

    #[test]
    fn finds_nested_sample_rate() {
        let dump = serde_json::json!({
            "a": null,
            "b": {"source": {"get_type": "SoundElement", "get_sample_rate": 8000}},
        });
        assert_eq!(find_sample_rate(&dump), Some(8000.0));
        assert_eq!(find_sample_rate(&serde_json::json!({"a": null})), None);
    }
}
