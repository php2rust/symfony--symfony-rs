//! Tests of the encoders.
//!
//! Upstream: none

mod chain_decoder_test;
mod chain_encoder_test;
mod csv_encoder_test;
mod json_decode_test;
mod json_encode_test;
mod json_encoder_test;
mod yaml_encoder_test;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

/// A PHP array literal with string keys.
pub fn array(entries: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(Key::from(*key), value.clone());
    }
    array
}

/// The `willReturnMap()` of the chain tests: `(format, $context['foo'],
/// result)`; a call no row matches returns the default `false`.
pub type ReturnMap = [(&'static str, Option<&'static str>, bool); 5];

/// `createEncoder1()` / `createDecoder1()`.
pub const MAP_1: ReturnMap = [
    ("format1", None, true),
    ("format2", None, false),
    ("format3", None, false),
    ("format3", Some("bar"), true),
    ("format3", Some("bar2"), false),
];

/// `createEncoder2()` / `createDecoder2()`.
pub const MAP_2: ReturnMap = [
    ("format1", None, false),
    ("format2", None, true),
    ("format3", None, false),
    ("format3", Some("bar"), false),
    ("format3", Some("bar2"), true),
];

/// Looks `(format, context)` up in a return map: the context must be `[]`
/// or `['foo' => $value]`, as PHPUnit compares the whole argument list.
pub fn lookup(map: &ReturnMap, format: &str, context: &PhpArray) -> bool {
    let foo_value = match context.len() {
        0 => None,
        1 => match context.get(&Key::from("foo")) {
            Some(Value::String(value)) => Some(value.to_string_lossy().into_owned()),
            _ => return false,
        },
        _ => return false,
    };
    map.iter().any(|(f, expected, result)| {
        *f == format && expected.map(str::to_owned) == foo_value && *result
    })
}

/// `['foo' => $value]`.
pub fn foo_context(value: &str) -> PhpArray {
    array(&[("foo", Value::from(value))])
}
mod xml_encoder_test;
