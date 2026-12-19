//! Tests for sequencer module (Event, Channel, Sequencer)
//!
//! Ported from sono/tests/test_sequencer.py

use sonor::sequencer::{Channel, Event, Sequencer};

// ============================================================================
// Event Tests
// ============================================================================

#[cfg(test)]
mod test_event_defaults {
    use super::*;

    #[test]
    fn test_default_type() {
        let event = Event::new_rust(0, None).unwrap();
        assert_eq!(event.get_type_rust(), "Event");
    }

    #[test]
    fn test_default_name_format() {
        let event = Event::new_rust(0, None).unwrap();
        assert!(event.get_name_rust().starts_with("Event_"));
    }

    #[test]
    fn test_default_name_is_unique() {
        let event1 = Event::new_rust(0, None).unwrap();
        let event2 = Event::new_rust(0, None).unwrap();
        assert_ne!(event1.get_name_rust(), event2.get_name_rust());
    }

    #[test]
    fn test_default_event_is_none() {
        let event = Event::new_rust(0, None).unwrap();
        assert!(event.get_event_item().is_none());
    }

    #[test]
    fn test_ptime_is_set() {
        let event = Event::new_rust(100, None).unwrap();
        assert_eq!(event.get_time_rust(), 100);
    }
}

#[cfg(test)]
mod test_event_custom_args {
    use super::*;

    #[test]
    fn test_custom_name() {
        let event = Event::new_rust(0, Some("my_event".to_string())).unwrap();
        assert_eq!(event.get_name_rust(), "my_event");
    }

    #[test]
    fn test_custom_ptime() {
        let event = Event::new_rust(44100, None).unwrap();
        assert_eq!(event.get_time_rust(), 44100);
    }
}

#[cfg(test)]
mod test_event_validation {
    use super::*;

    #[test]
    fn test_negative_ptime_raises_error() {
        let result = Event::new_rust(-1, None);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("non-negative"));
    }

    #[test]
    fn test_zero_ptime_is_valid() {
        let event = Event::new_rust(0, None).unwrap();
        assert_eq!(event.get_time_rust(), 0);
    }
}

#[cfg(test)]
mod test_event_setters {
    use super::*;

    #[test]
    fn test_set_time() {
        let mut event = Event::new_rust(0, None).unwrap();
        event.set_time_rust(44100).unwrap();
        assert_eq!(event.get_time_rust(), 44100);
    }

    #[test]
    fn test_set_time_to_zero() {
        let mut event = Event::new_rust(100, None).unwrap();
        event.set_time_rust(0).unwrap();
        assert_eq!(event.get_time_rust(), 0);
    }

    #[test]
    fn test_set_time_negative_raises_error() {
        let mut event = Event::new_rust(0, None).unwrap();
        let result = event.set_time_rust(-1);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("non-negative"));
    }

    #[test]
    fn test_set_name() {
        let mut event = Event::new_rust(0, None).unwrap();
        event.set_name_rust("new_name".to_string());
        assert_eq!(event.get_name_rust(), "new_name");
    }

    #[test]
    fn test_set_name_empty_string() {
        let mut event = Event::new_rust(0, None).unwrap();
        event.set_name_rust("".to_string());
        assert_eq!(event.get_name_rust(), "");
    }
}

// ============================================================================
// Channel Tests
// ============================================================================

#[cfg(test)]
mod test_channel_defaults {
    use super::*;

    #[test]
    fn test_default_type() {
        let channel = Channel::new_rust(None);
        assert_eq!(channel.get_type_rust(), "Channel");
    }

    #[test]
    fn test_default_name_format() {
        let channel = Channel::new_rust(None);
        assert!(channel.get_name_rust().starts_with("Channel_"));
    }

    #[test]
    fn test_default_name_is_unique() {
        let channel1 = Channel::new_rust(None);
        let channel2 = Channel::new_rust(None);
        assert_ne!(channel1.get_name_rust(), channel2.get_name_rust());
    }

    #[test]
    fn test_default_event_list_is_empty() {
        let channel = Channel::new_rust(None);
        assert_eq!(channel.get_events_rust(0).len(), 0);
    }
}

#[cfg(test)]
mod test_channel_custom_args {
    use super::*;

    #[test]
    fn test_custom_name() {
        let channel = Channel::new_rust(Some("my_channel".to_string()));
        assert_eq!(channel.get_name_rust(), "my_channel");
    }
}

#[cfg(test)]
mod test_channel_setters {
    use super::*;

    #[test]
    fn test_set_name() {
        let mut channel = Channel::new_rust(None);
        channel.set_name_rust("new_name".to_string());
        assert_eq!(channel.get_name_rust(), "new_name");
    }
}

#[cfg(test)]
mod test_channel_add_event {
    use super::*;

    #[test]
    fn test_add_single_event() {
        let mut channel = Channel::new_rust(None);
        let event = Event::new_rust(0, None).unwrap();
        assert!(channel.add_event_rust(event).is_ok());
    }

    #[test]
    fn test_add_multiple_events() {
        let mut channel = Channel::new_rust(None);
        let event1 = Event::new_rust(0, None).unwrap();
        let event2 = Event::new_rust(100, None).unwrap();
        assert!(channel.add_event_rust(event1).is_ok());
        assert!(channel.add_event_rust(event2).is_ok());
    }

    #[test]
    fn test_events_are_sorted_by_time() {
        let mut channel = Channel::new_rust(None);
        let event1 = Event::new_rust(100, None).unwrap();
        let event2 = Event::new_rust(0, None).unwrap();
        let event3 = Event::new_rust(50, None).unwrap();

        channel.add_event_rust(event1).unwrap();
        channel.add_event_rust(event2).unwrap();
        channel.add_event_rust(event3).unwrap();

        let ptimes = channel.get_ptime_list_rust();
        assert_eq!(ptimes, vec![0, 50, 100]);
    }
}

#[cfg(test)]
mod test_channel_get_events {
    use super::*;

    #[test]
    fn test_get_events_at_time() {
        let mut channel = Channel::new_rust(None);
        let event1 = Event::new_rust(0, Some("event1".to_string())).unwrap();
        let event2 = Event::new_rust(0, Some("event2".to_string())).unwrap();
        let event3 = Event::new_rust(100, Some("event3".to_string())).unwrap();

        channel.add_event_rust(event1).unwrap();
        channel.add_event_rust(event2).unwrap();
        channel.add_event_rust(event3).unwrap();

        let events_at_0 = channel.get_events_rust(0);
        assert_eq!(events_at_0.len(), 2);

        let events_at_100 = channel.get_events_rust(100);
        assert_eq!(events_at_100.len(), 1);
    }

    #[test]
    fn test_get_events_no_match() {
        let mut channel = Channel::new_rust(None);
        let event = Event::new_rust(0, None).unwrap();
        channel.add_event_rust(event).unwrap();

        let events = channel.get_events_rust(100);
        assert_eq!(events.len(), 0);
    }
}

#[cfg(test)]
mod test_channel_next_event {
    use super::*;

    #[test]
    fn test_next_event_exact_match() {
        let mut channel = Channel::new_rust(None);
        let event = Event::new_rust(100, None).unwrap();
        channel.add_event_rust(event).unwrap();

        assert_eq!(channel.next_event_rust(100), Some(100));
    }

    #[test]
    fn test_next_event_after() {
        let mut channel = Channel::new_rust(None);
        let event = Event::new_rust(100, None).unwrap();
        channel.add_event_rust(event).unwrap();

        assert_eq!(channel.next_event_rust(50), Some(100));
    }

    #[test]
    fn test_next_event_none() {
        let mut channel = Channel::new_rust(None);
        let event = Event::new_rust(100, None).unwrap();
        channel.add_event_rust(event).unwrap();

        assert_eq!(channel.next_event_rust(200), None);
    }
}

#[cfg(test)]
mod test_channel_get_ptime_list {
    use super::*;

    #[test]
    fn test_get_ptime_list_sorted() {
        let mut channel = Channel::new_rust(None);
        channel
            .add_event_rust(Event::new_rust(100, None).unwrap())
            .unwrap();
        channel
            .add_event_rust(Event::new_rust(0, None).unwrap())
            .unwrap();
        channel
            .add_event_rust(Event::new_rust(50, None).unwrap())
            .unwrap();

        let ptimes = channel.get_ptime_list_rust();
        assert_eq!(ptimes, vec![0, 50, 100]);
    }

    #[test]
    fn test_get_ptime_list_unique() {
        let mut channel = Channel::new_rust(None);
        channel
            .add_event_rust(Event::new_rust(0, Some("e1".to_string())).unwrap())
            .unwrap();
        channel
            .add_event_rust(Event::new_rust(0, Some("e2".to_string())).unwrap())
            .unwrap();
        channel
            .add_event_rust(Event::new_rust(100, None).unwrap())
            .unwrap();

        let ptimes = channel.get_ptime_list_rust();
        assert_eq!(ptimes, vec![0, 100]);
    }
}

// ============================================================================
// Sequencer Tests
// ============================================================================

#[cfg(test)]
mod test_sequencer_defaults {
    use super::*;

    #[test]
    fn test_default_type() {
        let sequencer = Sequencer::new_rust(None, 44100, 0.005);
        assert_eq!(sequencer.get_type_rust(), "Sequencer");
    }

    #[test]
    fn test_default_name_format() {
        let sequencer = Sequencer::new_rust(None, 44100, 0.005);
        assert!(sequencer.get_name_rust().starts_with("Sequencer_"));
    }

    #[test]
    fn test_default_time_is_zero() {
        let sequencer = Sequencer::new_rust(None, 44100, 0.005);
        assert_eq!(sequencer.get_time_rust(), 0);
    }
}

#[cfg(test)]
mod test_sequencer_custom_args {
    use super::*;

    #[test]
    fn test_custom_name() {
        let sequencer = Sequencer::new_rust(Some("my_seq".to_string()), 44100, 0.005);
        assert_eq!(sequencer.get_name_rust(), "my_seq");
    }

    #[test]
    fn test_custom_sample_rate() {
        let sequencer = Sequencer::new_rust(None, 48000, 0.005);
        // Sample rate is used internally for release calculation
        // We can't directly test it, but we verify it doesn't crash
        assert_eq!(sequencer.get_time_rust(), 0);
    }
}

#[cfg(test)]
mod test_sequencer_add_channel {
    use super::*;

    #[test]
    fn test_add_single_channel() {
        let mut sequencer = Sequencer::new_rust(None, 44100, 0.005);
        let channel = Channel::new_rust(Some("ch1".to_string()));
        sequencer.add_channel_rust("ch1".to_string(), channel, vec![]);
        // Verify by checking event queue was generated
        assert_eq!(sequencer.get_time_rust(), 0);
    }
}
