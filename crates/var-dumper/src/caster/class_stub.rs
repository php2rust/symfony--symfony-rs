//! Port of Symfony\Component\VarDumper\Caster\ClassStub.php: a class name
//! (or `Class::method`) shown with an ellipsis on its namespace and a link
//! to where the class is declared.
//!
//! The declaring file and line come from [`crate::reflection`]. A
//! callable's signature (`ReflectionCaster::getSignature()`) is not added,
//! and `wrapCallable()` is not ported: of `ReflectionCaster`, only
//! `castClosure()` is ported.
//!
//! Upstream: symfony/var-dumper Caster/ClassStub.php

use std::sync::Arc;

use php_value::{PhpString, Value};

use super::const_stub;
use crate::cloner::stub::{Kind, StubObject};
use crate::reflection;

/// `new ClassStub($identifier)`.
pub fn new(identifier: &str) -> Arc<StubObject> {
    let mut stub = const_stub::stub(identifier, None);
    stub.class = Value::from("");
    stub.value = Value::from(identifier);

    // ReflectionMethod, else ReflectionClass, of the class part
    let class = identifier
        .find("::")
        .filter(|i| *i > 0)
        .or_else(|| identifier.find("->").filter(|i| *i > 0))
        .map_or(identifier, |i| &identifier[..i]);
    let location = reflection::class_location(class);

    // finally
    if let Some(i) = identifier.rfind('\\').filter(|i| *i > 0) {
        let len = i64::try_from(identifier.len() - i).unwrap_or(i64::MAX);
        stub.attr.insert("ellipsis", Value::Int(len));
        stub.attr.insert("ellipsis-type", Value::from("class"));
        stub.attr.insert("ellipsis-tail", Value::Int(1));
    }

    if let Some(location) = location {
        stub.attr.insert(
            "file",
            Value::String(PhpString::from(location.file.as_slice())),
        );
        stub.attr.insert("line", Value::Int(location.line));
    }
    StubObject::new(Kind::ClassStub, stub)
}
