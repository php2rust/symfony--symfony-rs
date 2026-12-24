//! Port of Symfony\Component\VarDumper\Caster\SymfonyCaster.php:
//! `castUuid()` and `castUlid()`.
//!
//! The uid's conversions and date come from its PHP methods
//! (`toBase58()`, `toBase32()`, `toRfc4122()`, `getDateTime()`), as
//! upstream calls them. The casters of requests, HTTP clients, lazy
//! objects and the other Symfony classes are not ported.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Caster/SymfonyCaster.php

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Thrown, Value};

use super::caster::Caster;

const TIME_BASED: &str = "Symfony\\Component\\Uid\\TimeBasedUidInterface";

fn virtual_key(name: &str) -> Key {
    Key::from_bytes(format!("{}{name}", Caster::PREFIX_VIRTUAL).as_bytes())
}

/// `$object->$method()`; a method the object does not have is null.
fn call(object: &Object, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    object
        .call_method(method, arguments)
        .unwrap_or(Ok(Value::Null))
}

/// `$uid->getDateTime()->format($format)` of a time-based uid.
fn time(object: &Object, format: &str) -> Result<Option<Value>, Thrown> {
    if !object.instance_of(TIME_BASED) {
        return Ok(None);
    }
    let Value::Object(date) = call(object, "getDateTime", &[])? else {
        return Ok(None);
    };
    call(&date, "format", &[Value::from(format)]).map(Some)
}

/// `castUuid()`.
///
/// # Errors
///
/// What the uid's methods threw.
pub fn cast_uuid(uuid: &Value, mut a: PhpArray) -> Result<PhpArray, Thrown> {
    let Some(object) = uuid.as_object() else {
        return Ok(a);
    };
    a.insert(virtual_key("toBase58"), call(object, "toBase58", &[])?);
    a.insert(virtual_key("toBase32"), call(object, "toBase32", &[])?);
    if let Some(time) = time(object, "Y-m-d H:i:s.u \\U\\T\\C")? {
        a.insert(virtual_key("time"), time);
    }
    Ok(a)
}

/// `castUlid()`.
///
/// # Errors
///
/// What the uid's methods threw.
pub fn cast_ulid(ulid: &Value, mut a: PhpArray) -> Result<PhpArray, Thrown> {
    let Some(object) = ulid.as_object() else {
        return Ok(a);
    };
    a.insert(virtual_key("toBase58"), call(object, "toBase58", &[])?);
    a.insert(virtual_key("toRfc4122"), call(object, "toRfc4122", &[])?);
    if let Some(time) = time(object, "Y-m-d H:i:s.v \\U\\T\\C")? {
        a.insert(virtual_key("time"), time);
    }
    Ok(a)
}
