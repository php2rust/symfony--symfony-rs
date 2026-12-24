//! Port of Symfony\Component\VarDumper\Caster\ConstStub.php: a constant
//! shown by its name (its `__toString()` is its value).
//!
//! Upstream: symfony/var-dumper Caster/ConstStub.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;

use crate::cloner::stub::{Kind, Stub, StubObject};

/// The stub properties of `new ConstStub($name, $value)`; without a value
/// the value is the name.
pub fn stub(name: &str, value: Option<Value>) -> Stub {
    Stub {
        class: Value::from(name),
        value: value.unwrap_or_else(|| Value::from(name)),
        ..Stub::default()
    }
}

/// `new ConstStub($name, $value)`.
pub fn new(name: &str, value: Option<Value>) -> Arc<StubObject> {
    StubObject::new(Kind::ConstStub, stub(name, value))
}

/// `ConstStub::fromBitfield()`: the names of the bits set in `value`
/// (`values` maps a bit to its name), or the name of 0.
pub fn from_bitfield(value: i64, values: &[(i64, &str)]) -> Arc<StubObject> {
    let mut names: Vec<String> = values
        .iter()
        .filter(|(v, _)| value & v != 0)
        .map(|(_, name)| (*name).to_owned())
        .collect();
    if names.is_empty() {
        names.push(
            values
                .iter()
                .find(|(v, _)| *v == 0)
                .map_or_else(|| "0".to_owned(), |(_, name)| (*name).to_owned()),
        );
    }
    new(&names.join(" | "), Some(Value::Int(value)))
}
