//! Port of Symfony\Component\VarDumper\Caster\ClassDumpStub.php: a class
//! dumped from its name, with its source location and static properties.
//!
//! PHP reads the class by reflection. A Rust program has no class table
//! and no static property storage, so the caller gives the class's
//! [`ClassInfo`], its file and start line, and the current values of the
//! static properties that changed; any other static property has its
//! declared default (`null` for an untyped one without default), and a
//! typed one without default is uninitialized.
//!
//! Upstream: symfony/var-dumper Caster/ClassDumpStub.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::{ClassInfo, Visibility};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

use super::uninitialized_stub;
use crate::cloner::stub::{Kind, Stub, StubObject};

/// Where a class is declared: `getFileName()` and `getStartLine()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub file: PhpString,
    pub line: i64,
}

/// `new ClassDumpStub($class)`: the class `info` describes, declared at
/// `location` (none for an internal class), with the static property
/// values `values` gives by name.
pub fn new(
    info: &ClassInfo,
    location: Option<&Location>,
    values: &[(&str, Value)],
) -> Arc<StubObject> {
    let class = info.name.as_str();
    let mut attr = PhpArray::new();
    if let Some(location) = location.filter(|l| !l.file.as_bytes().is_empty()) {
        attr.insert("file", Value::String(location.file.clone()));
        attr.insert("line", Value::Int(location.line));
    }

    let mut properties = PhpArray::new();
    for property in info.properties.iter().filter(|p| p.is_static()) {
        let mut key = match property.visibility {
            Visibility::Public => property.name.clone().into_bytes(),
            Visibility::Protected => format!("\0*\0{}", property.name).into_bytes(),
            Visibility::Private => format!("\0{class}\0{}", property.name).into_bytes(),
        };
        key.extend_from_slice(b" (static)");
        let value = values
            .iter()
            .find(|(name, _)| *name == property.name)
            .map(|(_, value)| value.clone())
            .or_else(|| property.default.clone())
            .or_else(|| property.ty.is_none().then_some(Value::Null))
            .unwrap_or_else(|| uninitialized_stub::new(property).to_value());
        properties.insert(Key::from_bytes(&key), value);
    }

    StubObject::new(
        Kind::ClassDumpStub,
        Stub {
            r#type: Stub::TYPE_OBJECT,
            class: Value::from(class),
            value: Value::Array(properties),
            attr,
            ..Stub::default()
        },
    )
}
