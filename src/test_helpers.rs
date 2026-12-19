//! Test helper utilities for message-bus based testing
//!
//! This module provides utilities to test PyO3-wrapped elements without
//! requiring Python runtime or GIL access.

use std::collections::HashMap;

/// Helper to create a message for getting a property
pub fn msg_get(property: &str) -> HashMap<String, HashMap<String, Vec<String>>> {
    let mut msg = HashMap::new();
    let mut commands = HashMap::new();
    commands.insert(property.to_string(), vec!["get".to_string()]);
    msg.insert("commands".to_string(), commands);
    msg
}

/// Helper to create a message for setting a property
pub fn msg_set(property: &str, value: &str) -> HashMap<String, HashMap<String, Vec<String>>> {
    let mut msg = HashMap::new();
    let mut commands = HashMap::new();
    commands.insert(
        property.to_string(),
        vec!["set".to_string(), value.to_string()],
    );
    msg.insert("commands".to_string(), commands);
    msg
}

/// Helper to create a message for calling a method
pub fn msg_call(method: &str, args: Vec<String>) -> HashMap<String, HashMap<String, Vec<String>>> {
    let mut msg = HashMap::new();
    let mut commands = HashMap::new();
    let mut call_args = vec![method.to_string()];
    call_args.extend(args);
    commands.insert("call".to_string(), call_args);
    msg.insert("commands".to_string(), commands);
    msg
}

/// Helper to parse a float from message response
pub fn parse_float(response: &HashMap<String, String>, key: &str) -> Result<f64, String> {
    response
        .get(key)
        .ok_or_else(|| format!("Key '{}' not found in response", key))?
        .parse::<f64>()
        .map_err(|e| format!("Failed to parse float: {}", e))
}

/// Helper to parse an int from message response
pub fn parse_int(response: &HashMap<String, String>, key: &str) -> Result<i32, String> {
    response
        .get(key)
        .ok_or_else(|| format!("Key '{}' not found in response", key))?
        .parse::<i32>()
        .map_err(|e| format!("Failed to parse int: {}", e))
}

/// Helper to parse a bool from message response
pub fn parse_bool(response: &HashMap<String, String>, key: &str) -> Result<bool, String> {
    response
        .get(key)
        .ok_or_else(|| format!("Key '{}' not found in response", key))?
        .parse::<bool>()
        .map_err(|e| format!("Failed to parse bool: {}", e))
}

/// Helper to parse a string from message response
pub fn parse_string(response: &HashMap<String, String>, key: &str) -> Result<String, String> {
    response
        .get(key)
        .ok_or_else(|| format!("Key '{}' not found in response", key))
        .map(|s| s.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_msg_get_creates_correct_structure() {
        let msg = msg_get("frequency");
        assert!(msg.contains_key("commands"));
        let commands = msg.get("commands").unwrap();
        assert!(commands.contains_key("frequency"));
        assert_eq!(commands.get("frequency").unwrap(), &vec!["get".to_string()]);
    }

    #[test]
    fn test_msg_set_creates_correct_structure() {
        let msg = msg_set("frequency", "880.0");
        assert!(msg.contains_key("commands"));
        let commands = msg.get("commands").unwrap();
        assert!(commands.contains_key("frequency"));
        assert_eq!(
            commands.get("frequency").unwrap(),
            &vec!["set".to_string(), "880.0".to_string()]
        );
    }

    #[test]
    fn test_msg_call_creates_correct_structure() {
        let msg = msg_call("sample", vec![]);
        assert!(msg.contains_key("commands"));
        let commands = msg.get("commands").unwrap();
        assert!(commands.contains_key("call"));
        assert_eq!(commands.get("call").unwrap(), &vec!["sample".to_string()]);
    }

    #[test]
    fn test_parse_float_success() {
        let mut response = HashMap::new();
        response.insert("value".to_string(), "440.0".to_string());
        let result = parse_float(&response, "value");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 440.0);
    }

    #[test]
    fn test_parse_float_missing_key() {
        let response = HashMap::new();
        let result = parse_float(&response, "value");
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_float_invalid_value() {
        let mut response = HashMap::new();
        response.insert("value".to_string(), "not_a_number".to_string());
        let result = parse_float(&response, "value");
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_int_success() {
        let mut response = HashMap::new();
        response.insert("value".to_string(), "44100".to_string());
        let result = parse_int(&response, "value");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 44100);
    }

    #[test]
    fn test_parse_bool_success() {
        let mut response = HashMap::new();
        response.insert("value".to_string(), "true".to_string());
        let result = parse_bool(&response, "value");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), true);
    }

    #[test]
    fn test_parse_string_success() {
        let mut response = HashMap::new();
        response.insert("name".to_string(), "SoundElement_123".to_string());
        let result = parse_string(&response, "name");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "SoundElement_123");
    }
}
