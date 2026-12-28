//! The cache pool the accessor keeps its read info and write info in, and
//! the way it stores them.
//!
//! PHP passes any `CacheItemPoolInterface` and stores objects in it
//! (`ArrayAdapter` serializes them). Here [`CachePool`] is a trait object
//! over any psr-cache pool, and the stored objects are encoded as PHP
//! arrays of their fields, which every pool can keep.
//!
//! Upstream: none

use std::any::TypeId;

use php2rs_compatibility_tools::value::reflection::{Binding, Visibility};
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use symfony_cache::NullAdapter;
use symfony_property_info::{PropertyReadInfo, PropertyWriteInfo, ReadType, WriteType};

use crate::exception::Error;

/// A cache pool as the accessor uses it: `getItem()`, `isHit()`, `get()`
/// and `save()`.
pub trait CachePool: Send + Sync {
    /// The value stored under `key`, `None` on a miss.
    fn fetch(&self, key: &[u8]) -> Result<Option<Value>, Error>;

    /// Stores `value` under `key`.
    fn store(&self, key: &[u8], value: Value) -> Result<(), Error>;

    /// Whether the pool is a `NullAdapter`, which the accessor replaces by
    /// no pool.
    fn is_null_adapter(&self) -> bool;
}

fn pool_error(error: &psr_cache::Throwable) -> Error {
    Error::php(Thrown::new(
        "Psr\\Cache\\InvalidArgumentException",
        error.to_string(),
        0,
    ))
}

impl<P: CacheItemPoolInterface + 'static> CachePool for P {
    fn fetch(&self, key: &[u8]) -> Result<Option<Value>, Error> {
        let item = self.get_item(key).map_err(|e| pool_error(&e))?;
        Ok(item.is_hit().then(|| item.get()))
    }

    fn store(&self, key: &[u8], value: Value) -> Result<(), Error> {
        let mut item = self.get_item(key).map_err(|e| pool_error(&e))?;
        item.set(value);
        self.save(&item);
        Ok(())
    }

    fn is_null_adapter(&self) -> bool {
        TypeId::of::<P>() == TypeId::of::<NullAdapter>()
    }
}

fn field(array: &PhpArray, index: i64) -> Option<&Value> {
    array.get(&Key::Int(index))
}

fn text(value: Option<&Value>) -> Option<String> {
    match value {
        Some(Value::String(s)) => Some(s.to_string_lossy().into_owned()),
        _ => None,
    }
}

fn visibility_value(visibility: Visibility) -> Value {
    Value::string(visibility.as_str())
}

fn visibility_of(value: Option<&Value>) -> Option<Visibility> {
    match text(value)?.as_str() {
        "public" => Some(Visibility::Public),
        "protected" => Some(Visibility::Protected),
        "private" => Some(Visibility::Private),
        _ => None,
    }
}

fn binding_of(value: Option<&Value>) -> Option<Binding> {
    match value {
        Some(Value::Bool(true)) => Some(Binding::Static),
        Some(Value::Bool(false)) => Some(Binding::Instance),
        _ => None,
    }
}

/// A `?bool` as a cached value.
fn flag_value(flag: Option<bool>) -> Value {
    flag.map_or(Value::Null, Value::Bool)
}

fn flag_of(value: Option<&Value>) -> Option<bool> {
    match value {
        Some(Value::Bool(flag)) => Some(*flag),
        _ => None,
    }
}

/// A read info (or `null`) as a cached value.
pub fn encode_read_info(info: Option<&PropertyReadInfo>) -> Value {
    let Some(info) = info else {
        return Value::Null;
    };
    Value::Array(PhpArray::list([
        Value::string(info.get_type().as_str()),
        Value::string(info.get_name()),
        visibility_value(info.get_visibility()),
        Value::Bool(info.is_static()),
        Value::Bool(info.can_be_reference()),
        flag_value(info.has_hook()),
        flag_value(info.is_virtual()),
    ]))
}

/// A read info as the cache holds it: `None` is a cached `null`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedReadInfo(pub Option<PropertyReadInfo>);

/// A cached read info, `None` when the value is not one this module
/// stored.
pub fn decode_read_info(value: &Value) -> Option<CachedReadInfo> {
    let array = match value {
        Value::Null => return Some(CachedReadInfo(None)),
        Value::Array(array) => array,
        _ => return None,
    };
    let ty = match text(field(array, 0))?.as_str() {
        "method" => ReadType::Method,
        "property" => ReadType::Property,
        _ => return None,
    };
    Some(CachedReadInfo(Some(
        PropertyReadInfo::new(
            ty,
            text(field(array, 1))?,
            visibility_of(field(array, 2))?,
            binding_of(field(array, 3))?,
            matches!(field(array, 4), Some(Value::Bool(true))),
        )
        .with_hook(flag_of(field(array, 5)), flag_of(field(array, 6))),
    )))
}

fn write_type_of(name: &str) -> Option<WriteType> {
    Some(match name {
        "none" => WriteType::None,
        "method" => WriteType::Method,
        "property" => WriteType::Property,
        "adder_and_remover" => WriteType::AdderAndRemover,
        "constructor" => WriteType::Constructor,
        _ => return None,
    })
}

/// A write info as a cached value.
pub fn encode_write_info(info: &PropertyWriteInfo) -> Value {
    let optional =
        |info: Result<&PropertyWriteInfo, Thrown>| info.map_or(Value::Null, encode_write_info);
    Value::Array(PhpArray::list([
        Value::string(info.get_type().as_str()),
        info.get_name().map_or(Value::Null, Value::string),
        info.get_visibility().map_or(Value::Null, visibility_value),
        info.is_static().map_or(Value::Null, Value::Bool),
        optional(info.get_adder_info()),
        optional(info.get_remover_info()),
        Value::Array(PhpArray::list(
            info.get_errors().iter().map(|e| Value::string(e.as_str())),
        )),
        flag_value(info.has_hook()),
    ]))
}

/// A cached write info, `None` when the value is not one this module
/// stored.
pub fn decode_write_info(value: &Value) -> Option<PropertyWriteInfo> {
    let Value::Array(array) = value else {
        return None;
    };
    let mut info = PropertyWriteInfo::new(
        write_type_of(&text(field(array, 0))?)?,
        text(field(array, 1)),
        visibility_of(field(array, 2)),
        binding_of(field(array, 3)),
    )
    .with_hook(flag_of(field(array, 7)));
    if let Some(adder) = field(array, 4).filter(|v| !v.is_null()) {
        info.set_adder_info(decode_write_info(adder)?);
    }
    if let Some(remover) = field(array, 5).filter(|v| !v.is_null()) {
        info.set_remover_info(decode_write_info(remover)?);
    }
    if let Some(Value::Array(errors)) = field(array, 6) {
        info.set_errors(errors.values().filter_map(|e| text(Some(e))).collect());
    }
    Some(info)
}
