//! Helpers of the `DatePoint` type tests.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_clock::DatePoint;

/// `assertSame($expected, $actual)` on objects: the same object.
pub fn same(expected: &Value, actual: &Value) -> bool {
    match (expected, actual) {
        (Value::Object(expected), Value::Object(actual)) => Arc::ptr_eq(expected, actual),
        _ => false,
    }
}

/// The `DatePoint` of a value (`assertInstanceOf(DatePoint::class, ...)`).
#[track_caller]
pub fn date_point_of(value: &Value) -> DatePoint {
    value
        .as_object()
        .and_then(|o| o.downcast_ref::<DatePoint>())
        .cloned()
        .unwrap_or_else(|| panic!("not a DatePoint: {value:?}"))
}
