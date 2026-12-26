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
use super::class_stub;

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

/// `ErrorDetailsStamp::class`.
pub(crate) const ERROR_DETAILS_STAMP: &str =
    "Symfony\\Component\\Messenger\\Stamp\\ErrorDetailsStamp";
/// `HandledStamp::class`.
pub(crate) const HANDLED_STAMP: &str = "Symfony\\Component\\Messenger\\Stamp\\HandledStamp";
/// `SentStamp::class`.
pub(crate) const SENT_STAMP: &str = "Symfony\\Component\\Messenger\\Stamp\\SentStamp";

/// `castHandledStamp()`: a link to the handler. Handlers registered with an
/// alias are named `Class::method@alias`; the alias is stripped to link to
/// the method.
pub fn cast_handled_stamp(mut a: PhpArray) -> PhpArray {
    let key = Caster::private_key(HANDLED_STAMP, "handlerName");
    let Some(Value::String(name)) = a.get(&key).cloned() else {
        return a;
    };
    let name = name.to_string_lossy().into_owned();
    let at = name
        .find("::")
        .and_then(|i| name[i..].find('@').map(|j| i + j))
        .unwrap_or(name.len());
    let (name, alias) = name.split_at(at);

    let class = class_stub::new(name);
    if !alias.is_empty() {
        let mut stub = class.lock();
        let value = crate::string(&stub.value).to_string_lossy().into_owned();
        stub.value = Value::from(format!("{value}{alias}"));
        if let Some(Value::Int(ellipsis)) = stub.attr.get(&Key::from("ellipsis")).cloned() {
            let alias = i64::try_from(alias.len()).unwrap_or(i64::MAX);
            stub.attr.insert("ellipsis", Value::Int(ellipsis + alias));
        }
    }
    a.insert(key, class.to_value());
    a
}

/// `castErrorDetailsStamp()`: a link to the exception's class.
pub fn cast_error_details_stamp(a: PhpArray) -> PhpArray {
    link_class(a, ERROR_DETAILS_STAMP, "exceptionClass")
}

/// `castSentStamp()`: a link to the sender's class.
pub fn cast_sent_stamp(a: PhpArray) -> PhpArray {
    link_class(a, SENT_STAMP, "senderClass")
}

fn link_class(mut a: PhpArray, class: &str, property: &str) -> PhpArray {
    let key = Caster::private_key(class, property);
    if let Some(Value::String(name)) = a.get(&key).cloned() {
        a.insert(key, class_stub::new(&name.to_string_lossy()).to_value());
    }
    a
}
