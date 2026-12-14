//! Protocol definitions for audio elements
//!
//! This module defines the core traits that all audio elements must implement
//! to participate in the signal graph architecture.

use pyo3::prelude::*;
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
    fn get_type(&self) -> &'static str;
    
    /// Get the unique identifier of the element.
    fn get_name(&self) -> String;
    
    /// Process control messages to set or get properties.
    ///
    /// Returns a HashMap containing command results.
    fn msg(&mut self, msg: HashMap<String, HashMap<String, Vec<String>>>) -> HashMap<String, String>;
    
    /// Serialize the element's state for storage or factory use.
    ///
    /// Returns a HashMap containing all state needed to reconstruct the element.
    fn dump(&self) -> HashMap<String, serde_json::Value>;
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
        fn sample(&mut self) -> f64 { 0.0 }
        fn sample_pluck(&mut self) -> f64 { 0.0 }
        fn set_on(&mut self) {}
        fn set_off(&mut self) {}
        fn set_scale(&mut self, scale: f64) { self.scale = scale; }
        fn get_scale(&self) -> f64 { self.scale }
        fn get_type(&self) -> &'static str { "DummyElement" }
        fn get_name(&self) -> String { "dummy".to_string() }
        fn msg(&mut self, _msg: HashMap<String, HashMap<String, Vec<String>>>) -> HashMap<String, String> {
            HashMap::new()
        }
        fn dump(&self) -> HashMap<String, serde_json::Value> {
            HashMap::new()
        }
    }
    
    #[test]
    fn test_trait_object_creation() {
        let element: BoxedAudioElement = Box::new(DummyElement { scale: 1.0 });
        assert_eq!(element.get_type(), "DummyElement");
    }
}
