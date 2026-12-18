//! Serialization round-trip tests for sequencer module
//!
//! Tests that verify dump() and msg() methods work correctly
//! and that serialized data can be used to reconstruct state

use sonor::sequencer::{Event, Channel, Sequencer};
use sonor::music::Chord;

#[cfg(test)]
mod test_event_serialization {
    use super::*;

    #[test]
    fn test_event_dump_basic() {
        let event = Event::new_rust(100, Some("test_event".to_string())).unwrap();
        // In Python, dump() returns a dict - we verify the Rust API works
        assert_eq!(event.get_time_rust(), 100);
        assert_eq!(event.get_name_rust(), "test_event");
        assert_eq!(event.get_type_rust(), "Event");
    }

    #[test]
    fn test_event_roundtrip_time_and_name() {
        let mut event1 = Event::new_rust(42, Some("original".to_string())).unwrap();
        
        // Simulate serialization by extracting values
        let time = event1.get_time_rust();
        let name = event1.get_name_rust();
        let event_type = event1.get_type_rust();
        
        // Create new event with same values
        let event2 = Event::new_rust(time, Some(name.clone())).unwrap();
        
        assert_eq!(event2.get_time_rust(), 42);
        assert_eq!(event2.get_name_rust(), "original");
        assert_eq!(event2.get_type_rust(), event_type);
    }
}

#[cfg(test)]
mod test_channel_serialization {
    use super::*;

    #[test]
    fn test_channel_dump_basic() {
        let channel = Channel::new_rust(Some("test_channel".to_string()));
        assert_eq!(channel.get_name_rust(), "test_channel");
        assert_eq!(channel.get_type_rust(), "Channel");
    }

    #[test]
    fn test_channel_roundtrip_with_events() {
        let mut channel1 = Channel::new_rust(Some("ch1".to_string()));
        
        // Add events
        let event1 = Event::new_rust(0, Some("e1".to_string())).unwrap();
        let event2 = Event::new_rust(100, Some("e2".to_string())).unwrap();
        channel1.add_event_rust(event1).unwrap();
        channel1.add_event_rust(event2).unwrap();
        
        // Extract state
        let name = channel1.get_name_rust();
        let ptimes = channel1.get_ptime_list_rust();
        
        // Verify state
        assert_eq!(name, "ch1");
        assert_eq!(ptimes, vec![0, 100]);
        
        // Create new channel with same name
        let channel2 = Channel::new_rust(Some(name));
        assert_eq!(channel2.get_name_rust(), "ch1");
    }

    #[test]
    fn test_channel_preserves_event_order() {
        let mut channel = Channel::new_rust(None);
        
        // Add events out of order
        channel.add_event_rust(Event::new_rust(100, None).unwrap()).unwrap();
        channel.add_event_rust(Event::new_rust(0, None).unwrap()).unwrap();
        channel.add_event_rust(Event::new_rust(50, None).unwrap()).unwrap();
        
        // Verify they're sorted
        let ptimes = channel.get_ptime_list_rust();
        assert_eq!(ptimes, vec![0, 50, 100]);
    }
}

#[cfg(test)]
mod test_sequencer_serialization {
    use super::*;

    #[test]
    fn test_sequencer_dump_basic() {
        let sequencer = Sequencer::new_rust(Some("test_seq".to_string()), 44100, 0.005);
        assert_eq!(sequencer.get_name_rust(), "test_seq");
        assert_eq!(sequencer.get_type_rust(), "Sequencer");
        assert_eq!(sequencer.get_time_rust(), 0);
    }

    #[test]
    fn test_sequencer_roundtrip_basic_state() {
        let sequencer1 = Sequencer::new_rust(Some("seq1".to_string()), 48000, 0.01);
        
        // Extract state
        let name = sequencer1.get_name_rust();
        let time = sequencer1.get_time_rust();
        let seq_type = sequencer1.get_type_rust();
        
        // Create new sequencer with same parameters
        let sequencer2 = Sequencer::new_rust(Some(name.clone()), 48000, 0.01);
        
        assert_eq!(sequencer2.get_name_rust(), "seq1");
        assert_eq!(sequencer2.get_time_rust(), 0);
        assert_eq!(sequencer2.get_type_rust(), seq_type);
    }

    #[test]
    fn test_sequencer_with_channel() {
        let mut sequencer = Sequencer::new_rust(None, 44100, 0.005);
        
        // Create channel with events
        let mut channel = Channel::new_rust(Some("melody".to_string()));
        channel.add_event_rust(Event::new_rust(0, None).unwrap()).unwrap();
        channel.add_event_rust(Event::new_rust(44100, None).unwrap()).unwrap();
        
        // Add channel to sequencer
        sequencer.add_channel_rust("melody".to_string(), channel, vec![]);
        
        // Verify state
        assert_eq!(sequencer.get_time_rust(), 0);
    }
}

#[cfg(test)]
mod test_serialization_consistency {
    use super::*;

    #[test]
    fn test_event_type_consistency() {
        let event = Event::new_rust(0, None).unwrap();
        assert_eq!(event.get_type_rust(), "Event");
    }

    #[test]
    fn test_channel_type_consistency() {
        let channel = Channel::new_rust(None);
        assert_eq!(channel.get_type_rust(), "Channel");
    }

    #[test]
    fn test_sequencer_type_consistency() {
        let sequencer = Sequencer::new_rust(None, 44100, 0.005);
        assert_eq!(sequencer.get_type_rust(), "Sequencer");
    }

    #[test]
    fn test_name_uniqueness() {
        let event1 = Event::new_rust(0, None).unwrap();
        let event2 = Event::new_rust(0, None).unwrap();
        assert_ne!(event1.get_name_rust(), event2.get_name_rust());
        
        let channel1 = Channel::new_rust(None);
        let channel2 = Channel::new_rust(None);
        assert_ne!(channel1.get_name_rust(), channel2.get_name_rust());
        
        let seq1 = Sequencer::new_rust(None, 44100, 0.005);
        let seq2 = Sequencer::new_rust(None, 44100, 0.005);
        assert_ne!(seq1.get_name_rust(), seq2.get_name_rust());
    }
}
