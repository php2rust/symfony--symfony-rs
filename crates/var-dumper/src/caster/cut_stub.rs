//! Port of Symfony\Component\VarDumper\Caster\CutStub.php: a value whose
//! content is not dumped, only its type and size.
//!
//! A closure's signature is not added (`ReflectionCaster` is not ported).
//!
//! Upstream: symfony/var-dumper Caster/CutStub.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;

use crate::cloner::stub::{Kind, Stub, StubObject};

/// The stub properties of `new CutStub($value)`.
pub fn stub(value: &Value) -> Stub {
    let mut stub = Stub {
        value: value.clone(),
        ..Stub::default()
    };
    match value {
        Value::Object(object) => {
            stub.r#type = Stub::TYPE_OBJECT;
            stub.class = Value::from(php2rs_compatibility_tools::value::value::debug_class_name(
                object.class(),
            ));
            stub.cut = -1;
        }
        Value::Array(array) => {
            stub.r#type = Stub::TYPE_ARRAY;
            stub.class = Value::Int(Stub::ARRAY_ASSOC);
            stub.cut = i64::try_from(array.len()).unwrap_or(i64::MAX);
            stub.value = Value::Int(stub.cut);
        }
        Value::Resource(resource) => {
            stub.r#type = Stub::TYPE_RESOURCE;
            stub.handle = resource.id();
            stub.class = Value::from(match resource.resource_type() {
                "Unknown" => "Closed",
                other => other,
            });
            stub.cut = -1;
        }
        Value::String(s) => {
            stub.r#type = Stub::TYPE_STRING;
            let bytes = s.as_bytes();
            let (class, len) = match str::from_utf8(bytes) {
                Ok(text) => (Stub::STRING_UTF8, text.chars().count()),
                Err(_) => (Stub::STRING_BINARY, bytes.len()),
            };
            stub.class = Value::Int(class);
            stub.cut = i64::try_from(len).unwrap_or(i64::MAX);
            stub.value = Value::from("");
        }
        _ => {}
    }
    stub
}

/// `new CutStub($value)`.
pub fn new(value: &Value) -> Arc<StubObject> {
    StubObject::new(Kind::CutStub, stub(value))
}
