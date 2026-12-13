//! The method bodies of the recorded test classes that are more than
//! plain statements, as Rust functions.
//!
//! Upstream: none

use std::collections::HashMap;

use php_value::{Thrown, Value, ops};

use super::{RustBody, This};

fn runtime_exception(message: &str) -> Thrown {
    Thrown::new("RuntimeException", message, 0)
}

/// `return $this->foo.$this->bar;`
fn foo_dot_bar(this: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    ops::concat(&this.get("foo")?, &this.get("bar")?)
}

/// `throw new \RuntimeException('Dummy::otherMethod() should not be called');`
fn other_method(_: &This<'_>, _: &[Value]) -> Result<Value, Thrown> {
    Err(runtime_exception("Dummy::otherMethod() should not be called"))
}

/// The bodies by `lower-case class::lower-case method`, the class under
/// `Tests\`.
pub fn bodies() -> HashMap<String, RustBody> {
    let list: Vec<(&str, &str, RustBody)> = vec![
        ("Normalizer\\Features\\ObjectDummy", "getFooBar", foo_dot_bar),
        ("Normalizer\\Features\\ObjectDummy", "otherMethod", other_method),
    ];
    list.into_iter()
        .map(|(class, method, body)| {
            (
                format!("{}{class}::{method}", super::TESTS).to_ascii_lowercase(),
                body,
            )
        })
        .collect()
}
