//! Helpers for the dynamic (JSON-shaped) side of the element protocol.
//!
//! `AudioElement::dump_value` and `AudioElement::msg_value` speak the same
//! nested structure as sono's `dump()` and `msg()`. The flat, string-valued
//! `dump()`/`msg()` trait methods are derived from them here, so every element
//! has a single source of truth for its serialized form.

use crate::protocol::AudioElement;
use serde_json::{Map, Value};
use std::collections::HashMap;

/// Numeric message format accepted by `AudioElement::msg`.
pub type NumericMsg = HashMap<String, HashMap<String, Vec<f64>>>;

/// Auto-generate a unique element name such as `SoundElement_1234`.
pub(crate) fn auto_name(kind: &str) -> String {
    format!("{}_{}", kind, rand::random::<u64>())
}

/// Use `name` unless it is missing or empty (sono's `name or f"..."`).
pub(crate) fn name_or_auto(name: Option<String>, kind: &str) -> String {
    name.filter(|n| !n.is_empty())
        .unwrap_or_else(|| auto_name(kind))
}

/// Round half to even, matching Python's built-in `round()`.
pub(crate) fn round_half_even(x: f64) -> f64 {
    let floor = x.floor();
    let diff = x - floor;
    if diff < 0.5 || (diff == 0.5 && floor % 2.0 == 0.0) {
        floor
    } else {
        floor + 1.0
    }
}

// ---------------------------------------------------------------------------
// Message arguments
// ---------------------------------------------------------------------------

pub(crate) fn arg_f64(args: &Value, i: usize) -> Result<f64, String> {
    args.get(i)
        .and_then(Value::as_f64)
        .ok_or_else(|| format!("message argument {} must be a number", i))
}

pub(crate) fn arg_int(args: &Value, i: usize) -> Result<i64, String> {
    let v = args.get(i);
    v.and_then(Value::as_i64)
        .or_else(|| {
            v.and_then(Value::as_f64)
                .filter(|f| f.fract() == 0.0)
                .map(|f| f as i64)
        })
        .ok_or_else(|| format!("message argument {} must be an integer", i))
}

pub(crate) fn arg_i32(args: &Value, i: usize) -> Result<i32, String> {
    i32::try_from(arg_int(args, i)?).map_err(|_| format!("message argument {} out of range", i))
}

pub(crate) fn arg_str(args: &Value, i: usize) -> Result<&str, String> {
    args.get(i)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("message argument {} must be a string", i))
}

pub(crate) fn arg_bool(args: &Value, i: usize) -> Result<bool, String> {
    match args.get(i) {
        Some(Value::Bool(b)) => Ok(*b),
        Some(Value::Number(n)) => Ok(n.as_f64() != Some(0.0)),
        _ => Err(format!("message argument {} must be a bool", i)),
    }
}

/// Run every command in `msg` addressed to `name`, in order.
///
/// The handler returns `Some(value)` for commands that produce a result.
pub(crate) fn run_commands(
    name: &str,
    msg: &Value,
    mut handler: impl FnMut(&str, &Value) -> Result<Option<Value>, String>,
) -> Result<Map<String, Value>, String> {
    let mut results = Map::new();
    if let Some(commands) = msg.get(name).and_then(Value::as_object) {
        for (cmd, args) in commands {
            if let Some(value) = handler(cmd, args)? {
                results.insert(cmd.clone(), value);
            }
        }
    }
    Ok(results)
}

/// Wrap results as `{name: {...}}`, the shape every `msg()` returns.
pub(crate) fn named(name: &str, results: Map<String, Value>) -> Value {
    let mut outer = Map::new();
    outer.insert(name.to_string(), Value::Object(results));
    Value::Object(outer)
}

// ---------------------------------------------------------------------------
// Flat string formats
// ---------------------------------------------------------------------------

fn short_key(key: &str) -> &str {
    key.strip_prefix("get_").unwrap_or(key)
}

fn scalar_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Number(n) if n.is_f64() => n.as_f64().unwrap_or(0.0).to_string(),
        other => other.to_string(),
    }
}

/// Flatten a nested dump to `HashMap<String, String>`: the `get_` prefix is
/// dropped, children become JSON strings and missing children are omitted.
pub(crate) fn flat_dump(value: &Value) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if let Some(object) = value.as_object() {
        for (key, v) in object {
            let text = match v {
                Value::Null => continue,
                Value::Object(_) => serde_json::to_string(&flat_dump(v)).unwrap_or_default(),
                other => scalar_string(other),
            };
            map.insert(short_key(key).to_string(), text);
        }
    }
    map
}

/// Inverse of [`flat_dump`], used for elements that only implement `dump()`.
pub(crate) fn unflatten_dump(flat: HashMap<String, String>) -> Value {
    const CHILDREN: [&str; 6] = ["a", "b", "source", "envelope", "carrier", "modulator"];
    let mut entries: Vec<_> = flat.into_iter().collect();
    entries.sort();
    let mut map = Map::new();
    for (key, text) in entries {
        if CHILDREN.contains(&key.as_str()) {
            if let Ok(child) = serde_json::from_str::<HashMap<String, String>>(&text) {
                map.insert(key, unflatten_dump(child));
                continue;
            }
        }
        let value = match text.parse::<f64>() {
            Ok(n) if key != "name" => serde_json::json!(n),
            _ => Value::String(text),
        };
        map.insert(format!("get_{}", key), value);
    }
    Value::Object(map)
}

/// Drop the `get_` prefixes of a nested dump but keep its JSON types.
pub(crate) fn short_dump(value: &Value) -> Value {
    match value {
        Value::Object(object) => Value::Object(
            object
                .iter()
                .map(|(k, v)| (short_key(k).to_string(), short_dump(v)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn flatten_results(value: &Value, out: &mut HashMap<String, String>) {
    if let Some(object) = value.as_object() {
        for (key, v) in object {
            if v.is_object() {
                flatten_results(v, out);
            } else {
                out.insert(key.clone(), scalar_string(v));
            }
        }
    }
}

/// Implement the numeric `AudioElement::msg` on top of `msg_value`.
///
/// Results of the whole subtree are merged into one flat map. A rejected
/// command is reported under the key `"error"`.
pub(crate) fn numeric_msg<E: AudioElement + ?Sized>(
    element: &mut E,
    msg: NumericMsg,
) -> HashMap<String, String> {
    let value = serde_json::to_value(msg).unwrap_or(Value::Null);
    let mut out = HashMap::new();
    match element.msg_value(&value) {
        Ok(results) => flatten_results(&results, &mut out),
        Err(error) => {
            out.insert("error".to_string(), error);
        }
    }
    out
}

/// Provides the flat `msg`/`dump` trait methods from `msg_value`/`dump_value`.
macro_rules! flat_protocol {
    () => {
        fn msg(
            &mut self,
            msg: std::collections::HashMap<String, std::collections::HashMap<String, Vec<f64>>>,
        ) -> std::collections::HashMap<String, String> {
            crate::value::numeric_msg(self, msg)
        }

        fn dump(&self) -> std::collections::HashMap<String, String> {
            crate::value::flat_dump(&self.dump_value())
        }
    };
}
pub(crate) use flat_protocol;

/// Direct Rust API shared by every element (no Python runtime needed).
macro_rules! rust_api {
    ($t:ident) => {
        impl $t {
            /// Type identifier, e.g. `"SoundElement"`.
            pub const TYPE: &'static str = stringify!($t);

            pub fn sample_rust(&mut self) -> f64 {
                AudioElement::sample(self)
            }

            pub fn sample_pluck_rust(&mut self) -> f64 {
                AudioElement::sample_pluck(self)
            }

            pub fn set_on_rust(&mut self) {
                AudioElement::set_on(self)
            }

            pub fn set_off_rust(&mut self) {
                AudioElement::set_off(self)
            }

            pub fn set_scale_rust(&mut self, scale: f64) {
                AudioElement::set_scale(self, scale)
            }

            pub fn get_scale(&self) -> f64 {
                AudioElement::get_scale(self)
            }

            pub fn get_scale_rust(&self) -> f64 {
                AudioElement::get_scale(self)
            }

            pub fn get_name(&self) -> String {
                self.name.clone()
            }

            pub fn get_name_rust(&self) -> String {
                self.name.clone()
            }

            pub fn get_type_rust(&self) -> &'static str {
                Self::TYPE
            }
        }
    };
}
pub(crate) use rust_api;
