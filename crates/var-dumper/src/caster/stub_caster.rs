//! Port of Symfony\Component\VarDumper\Caster\StubCaster.php: casters for
//! the stubs themselves, and `cutInternals()`.
//!
//! Upstream: symfony/var-dumper Caster/StubCaster.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::caster::Caster;
use crate::cloner::stub::{Kind, Stub, StubObject};

/// `castStub()`: a nested stub object is dumped as the value it stands
/// for.
pub fn cast_stub(c: &Value, a: PhpArray, stub: &mut Stub, is_nested: bool) -> PhpArray {
    if !is_nested {
        return a;
    }
    let Some(c) = StubObject::from_value(c) else {
        return a;
    };
    let c = c.get();
    stub.r#type = c.r#type;
    stub.class = c.class.clone();
    stub.value = c.value.clone();
    stub.handle = c.handle;
    stub.cut = c.cut;
    stub.attr = c.attr.clone();

    let empty_class = match &c.class {
        Value::String(s) => s.as_bytes().is_empty(),
        Value::Int(i) => *i == 0,
        Value::Null => true,
        _ => false,
    };
    if c.r#type == Stub::TYPE_REF
        && empty_class
        && matches!(&c.value, Value::String(s) if str::from_utf8(s.as_bytes()).is_err())
    {
        stub.r#type = Stub::TYPE_STRING;
        stub.class = Value::Int(Stub::STRING_BINARY);
    }
    PhpArray::new()
}

/// `castClassDump()`: a nested `ClassDumpStub` is dumped as an object of
/// its class, with its static properties.
pub fn cast_class_dump(c: &Value, a: PhpArray, stub: &mut Stub, is_nested: bool) -> PhpArray {
    if !is_nested {
        return a;
    }
    let Some(c) = StubObject::from_value(c) else {
        return a;
    };
    let c = c.get();
    stub.class = c.class;
    stub.attr = c.attr;
    stub.handle = 0;
    match c.value {
        Value::Array(value) => value,
        _ => PhpArray::new(),
    }
}

/// `castCutArray()`: only the preserved keys of a nested `CutArrayStub`.
pub fn cast_cut_array(c: &Value, a: PhpArray, _stub: &mut Stub, is_nested: bool) -> PhpArray {
    if !is_nested {
        return a;
    }
    match StubObject::from_value(c).as_deref().map(StubObject::kind) {
        Some(Kind::CutArrayStub(preserved)) => preserved.clone(),
        _ => a,
    }
}

/// `cutInternals()`: a nested object's properties are cut.
pub fn cut_internals(_obj: &Value, a: PhpArray, stub: &mut Stub, is_nested: bool) -> PhpArray {
    if is_nested {
        stub.cut += i64::try_from(a.len()).unwrap_or(i64::MAX);
        return PhpArray::new();
    }
    a
}

/// `castEnum()`: a nested `EnumStub` is dumped as a nameless object whose
/// virtual properties are its values.
pub fn cast_enum(c: &Value, a: PhpArray, stub: &mut Stub, is_nested: bool) -> PhpArray {
    if !is_nested {
        return a;
    }
    let Some(object) = StubObject::from_value(c) else {
        return a;
    };
    let dump_keys = object.kind().dump_keys() == Some(true);
    let c = object.get();
    stub.class = if dump_keys {
        Value::from("")
    } else {
        Value::Null
    };
    stub.handle = 0;
    stub.value = Value::Null;
    stub.cut = c.cut;
    stub.attr = c.attr.clone();

    let mut out = PhpArray::new();
    if let Value::Array(values) = &c.value {
        for (k, v) in values.iter() {
            let bytes = k.bytes();
            let key = if bytes.first() == Some(&0) {
                k.clone()
            } else {
                Key::from_bytes(&[Caster::PREFIX_VIRTUAL.as_bytes(), &bytes].concat())
            };
            out.insert(key, v.clone());
        }
    }
    out
}

/// `castScalar()`: a `ScalarStub` is dumped as a "default" scalar.
pub fn cast_scalar(scalar_stub: &Value, a: PhpArray, stub: &mut Stub) -> PhpArray {
    stub.r#type = Stub::TYPE_SCALAR;
    let value = StubObject::from_value(scalar_stub).map_or(Value::Null, |s| s.get().value);
    stub.attr.insert("value", value);
    a
}
