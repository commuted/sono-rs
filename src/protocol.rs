//! Protocol definitions for audio elements
//!
//! This module defines the core traits that all audio elements must implement
//! to participate in the signal graph architecture.

use crate::declick;
use crate::value;
use serde_json::Value;
use std::any::Any;
use std::collections::HashMap;

/// Core trait for all audio elements in the signal graph.
///
/// This trait ensures all audio elements can be composed uniformly,
/// regardless of their specific implementation.
pub trait AudioElement: Send {
    /// Generate the next audio sample.
    ///
    /// Returns audio sample value, typically in range [-1.0, 1.0]
    fn sample(&mut self) -> f64;

    /// Generate the next sample with pluck envelope triggering.
    ///
    /// This method propagates pluck triggers through the element tree,
    /// allowing embedded Pluck envelopes to be armed regardless of
    /// their position in the hierarchy.
    fn sample_pluck(&mut self) -> f64;

    /// Activate the audio element.
    ///
    /// Typically resets phase and prepares the element for sample generation.
    fn set_on(&mut self);

    /// Deactivate the audio element.
    ///
    /// May trigger release phases in envelopes or graceful shutdown.
    fn set_off(&mut self);

    /// Set the amplitude scaling factor.
    fn set_scale(&mut self, scale: f64);

    /// Get the current amplitude scaling factor.
    fn get_scale(&self) -> f64;

    /// Get the type identifier of the element.
    fn get_type(&self) -> String;

    /// Get the unique identifier of the element.
    fn get_name(&self) -> String;

    /// Process control messages to set or get properties.
    ///
    /// Returns a HashMap containing command results.
    fn msg(&mut self, msg: HashMap<String, HashMap<String, Vec<f64>>>) -> HashMap<String, String>;

    /// Serialize the element's state for storage or factory use.
    ///
    /// Returns a HashMap containing all state needed to reconstruct the element.
    fn dump(&self) -> HashMap<String, String>;

    /// Serialize the whole subtree in sono's nested format.
    ///
    /// The result has the same keys as sono's `dump()` (`get_type`,
    /// `get_name`, ..., with children nested) and is what
    /// [`crate::music::element_from_dump`] consumes.
    fn dump_value(&self) -> Value {
        value::unflatten_dump(self.dump())
    }

    /// Process a message of the form `{name: {command: [args]}}`.
    ///
    /// Returns `{name: {command: result, child: {...}}}` like sono's `msg()`,
    /// or an error if a command was rejected (e.g. a negative frequency).
    fn msg_value(&mut self, msg: &Value) -> Result<Value, String> {
        let mut numeric = value::NumericMsg::new();
        for (name, commands) in msg.as_object().into_iter().flatten() {
            let entry = numeric.entry(name.clone()).or_default();
            for (cmd, args) in commands.as_object().into_iter().flatten() {
                let args = args.as_array().into_iter().flatten();
                entry.insert(cmd.clone(), args.filter_map(Value::as_f64).collect());
            }
        }
        let results = self.msg(numeric);
        Ok(value::named(
            &self.get_name(),
            results
                .into_iter()
                .map(|(k, v)| (k, Value::String(v)))
                .collect(),
        ))
    }

    /// Current frequency, for elements usable as an FM carrier.
    fn carrier_frequency(&self) -> Option<f64> {
        None
    }

    /// Set the frequency, for elements usable as an FM carrier.
    fn set_carrier_frequency(&mut self, _frequency: f64) {}

    /// Start an envelope. Equivalent to `set_on()` for everything else.
    fn trigger(&mut self) {
        self.set_on();
    }

    /// Enter an envelope's release phase. Equivalent to `set_off()` otherwise.
    fn release_envelope(&mut self) {
        self.set_off();
    }

    /// Sample rate of this element or, if it has none, of the first one below it.
    fn find_sample_rate(&self) -> Option<f64> {
        declick::find_sample_rate(&self.dump_value())
    }

    /// This element as `Any`, for elements that can be recognized again.
    ///
    /// Language bindings implement it for their wrappers, to get back to the
    /// object in the other language.
    #[doc(hidden)]
    fn as_any(&self) -> Option<&dyn Any> {
        None
    }
}

/// Trait for elements that can modulate parameters.
///
/// Examples: LFO, ADSR envelope, other control signals
pub trait ModulationSource: Send {
    /// Get the current modulation value.
    ///
    /// Range depends on source type.
    fn get_modulation_value(&mut self) -> f64;

    /// Trigger the modulation source (e.g., start envelope).
    ///
    /// Optional - not all modulation sources need triggering.
    fn trigger(&mut self) {
        // Default implementation does nothing
    }

    /// Release the modulation source (e.g., envelope release phase).
    ///
    /// Optional - not all modulation sources have release.
    fn release(&mut self) {
        // Default implementation does nothing
    }
}

/// Wrapper type for boxed audio elements to enable dynamic dispatch
pub type BoxedAudioElement = Box<dyn AudioElement>;

/// Wrapper type for boxed modulation sources
pub type BoxedModulationSource = Box<dyn ModulationSource>;

#[cfg(test)]
mod tests {
    use super::*;

    // Test that we can create trait objects
    struct DummyElement {
        scale: f64,
    }

    impl AudioElement for DummyElement {
        fn sample(&mut self) -> f64 {
            0.0
        }
        fn sample_pluck(&mut self) -> f64 {
            0.0
        }
        fn set_on(&mut self) {}
        fn set_off(&mut self) {}
        fn set_scale(&mut self, scale: f64) {
            self.scale = scale;
        }
        fn get_scale(&self) -> f64 {
            self.scale
        }
        fn get_type(&self) -> String {
            "DummyElement".to_string()
        }
        fn get_name(&self) -> String {
            "dummy".to_string()
        }
        fn msg(
            &mut self,
            _msg: HashMap<String, HashMap<String, Vec<f64>>>,
        ) -> HashMap<String, String> {
            HashMap::new()
        }
        fn dump(&self) -> HashMap<String, String> {
            HashMap::new()
        }
    }

    #[test]
    fn test_trait_object_creation() {
        let element: BoxedAudioElement = Box::new(DummyElement { scale: 1.0 });
        assert_eq!(element.get_type(), "DummyElement");
    }
}
