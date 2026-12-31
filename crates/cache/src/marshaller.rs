//! Port of Symfony\Component\Cache\Marshaller\MarshallerInterface.php and
//! DefaultMarshaller.php: values to strings with PHP's `serialize()`, and
//! back with `unserialize()` (php-value's, which writes and reads PHP's
//! format byte for byte).
//!
//! PHP can build an object of any class it can autoload; this port builds
//! `stdClass`, the date classes, the pools' `ValueWrapper`, the classes given
//! to [`register_class`] and the cases of the enums given to
//! [`register_enum`]. Any other class is one PHP cannot find: upstream's
//! `unserialize_callback_func` handler throws
//! `DomainException('Class not found: <class>')`, and so does
//! [`DefaultMarshaller::unmarshall`]. A value that holds a closure or a
//! generator cannot be serialized, as PHP's `serialize()` throws for them.
//! The `igbinary` extension is not there: asking for it throws
//! upstream's `CacheException`, and a string in igbinary's format gives
//! upstream's `RuntimeException`.
//!
//! When `unserialize()` fails, PHP's notice gives the offset where it
//! failed (`unserialize(): Error at offset X of Y bytes`, read again
//! from a second `unserialize()` that collects its warnings, as
//! php-value has no `error_get_last()`); "Failed to unserialize values."
//! when there is none.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Marshaller/MarshallerInterface.php Marshaller/DefaultMarshaller.php

use std::error::Error;
use std::fmt;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::date::object::DateTime;
use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::object::{EnumCase, GenericObject};
use php2rs_compatibility_tools::value::serialize::{
    Classes, Constructor, Unserializer, try_serialize,
};
use php2rs_compatibility_tools::value::value::new_object;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value, error_handler};
use psr_cache::Throwable;

use crate::exception::{Exception, Kind};
use crate::value_wrapper::{self, Packed, ValueWrapper};

/// A PHP exception of a built-in class that the marshaller throws
/// (`DomainException`, `RuntimeException`, `ValueError`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhpException {
    /// The class name.
    pub class: &'static str,
    /// `getMessage()`.
    pub message: String,
}

impl PhpException {
    pub(crate) fn thrown(class: &'static str, message: impl Into<String>) -> Throwable {
        Arc::new(Self {
            class,
            message: message.into(),
        })
    }

    /// The exception behind a thrown error, if it is one.
    pub fn of<'a>(error: &'a (dyn Error + Send + Sync + 'static)) -> Option<&'a Self> {
        error.downcast_ref::<Self>()
    }
}

impl fmt::Display for PhpException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for PhpException {}

/// The serialized values, by id, and the ids that failed.
pub type Marshalled = (Vec<(Vec<u8>, PhpString)>, Vec<Vec<u8>>);

/// `MarshallerInterface`: serializes and unserializes the values of a
/// pool.
pub trait MarshallerInterface: Send + Sync + fmt::Debug {
    /// `marshall($values, $failed)`: the values that could be serialized,
    /// and the ids of those that could not.
    ///
    /// # Errors
    ///
    /// What the marshaller throws for a value it cannot serialize, when
    /// it is set to throw.
    fn marshall(&self, values: &[(Vec<u8>, Value)]) -> Result<Marshalled, Throwable>;

    /// `unmarshall($value)`.
    ///
    /// # Errors
    ///
    /// The value cannot be unserialized.
    fn unmarshall(&self, value: &[u8]) -> Result<Value, Throwable>;
}

/// The name the wrapper's class takes inside php-value: PHP's is the
/// single byte `0xA9`, which a Rust `&str` cannot hold.
const WRAPPER_CLASS: &str = "\u{a9}";

/// The classes `unserialize()` may build, with those that a crate defines
/// with `php2rs_compatibility_tools::value::serialize::declare_class()`.
static CLASSES: LazyLock<RwLock<Classes>> = LazyLock::new(|| {
    let mut classes = Classes::new();
    classes.allow("stdClass");
    classes.allow(WRAPPER_CLASS);
    classes.allow_with_try(
        "DateTime",
        Arc::new(|data| match DateTime::object(date("DateTime", &data)?) {
            Value::Object(object) => Ok(object),
            _ => Err(invalid_date("DateTime")),
        }),
    );
    classes.allow_with_try(
        "DateTimeImmutable",
        Arc::new(|data| Ok(new_object(date("DateTimeImmutable", &data)?))),
    );
    classes.allow_with_try(
        "DateTimeZone",
        Arc::new(|data| Ok(new_object(zone("DateTimeZone", &data)?))),
    );
    RwLock::new(classes)
});

/// The enums whose cases `unserialize()` may give.
static ENUMS: LazyLock<RwLock<Registry>> = LazyLock::new(|| RwLock::new(Registry::empty()));

fn invalid_date(class: &str) -> Thrown {
    Thrown::new(
        "Error",
        format!("Invalid serialization data for {class} object"),
        0,
    )
}

/// The string property `name` of a serialized date or zone.
fn date_text(class: &str, data: &PhpArray, name: &str) -> Result<String, Thrown> {
    match data.get(&name.into()) {
        Some(Value::String(text)) => Ok(text.to_string_lossy().into_owned()),
        _ => Err(invalid_date(class)),
    }
}

/// `DateTimeZone::__unserialize()`: `timezone_type` and `timezone`.
fn zone(class: &str, data: &PhpArray) -> Result<DateTimeZone, Thrown> {
    DateTimeZone::new(&date_text(class, data, "timezone")?).map_err(|_| invalid_date(class))
}

/// `__unserialize()` of `DateTime` and `DateTimeImmutable`: `date`,
/// `timezone_type` and `timezone`.
fn date(class: &str, data: &PhpArray) -> Result<DateTimeImmutable, Thrown> {
    let zone = zone(class, data)?;
    DateTimeImmutable::new(&date_text(class, data, "date")?, Some(&zone))
        .map_err(|_| invalid_date(class))
}

/// Lets `unmarshall()` build objects of a class, as PHP builds those of
/// any class it can load.
pub fn register_class(class: &str, constructor: Constructor) {
    CLASSES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .allow_with(class, constructor);
}

/// Lets `unmarshall()` give the cases of an enum, as PHP gives those of
/// any enum it can load.
pub fn register_enum(class: &str, cases: Vec<EnumCase>) {
    ENUMS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .define_enum(class, cases);
}

/// `DefaultMarshaller`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultMarshaller {
    throw_on_serialization_failure: bool,
}

impl DefaultMarshaller {
    /// `new DefaultMarshaller($useIgbinarySerialize,
    /// $throwOnSerializationFailure)`.
    ///
    /// # Errors
    ///
    /// Upstream's `CacheException` when igbinary is asked for: the
    /// extension is not there.
    pub fn new(
        use_igbinary_serialize: Option<bool>,
        throw_on_serialization_failure: bool,
    ) -> Result<Self, Throwable> {
        if use_igbinary_serialize == Some(true) {
            return Err(Exception::new(
                Kind::Cache,
                "The \"igbinary\" PHP extension is not loaded.",
            )
            .thrown());
        }
        Ok(Self {
            throw_on_serialization_failure,
        })
    }
}

/// The exception `serialize()` throws for a value, if any: PHP refuses
/// closures, generators, `\SplFileInfo` and other built-in classes
/// (`php2rs_compatibility_tools::value::serialize::try_serialize()`).
pub(crate) fn not_serializable(value: &Value) -> Option<String> {
    try_serialize(value)
        .err()
        .map(|thrown| thrown.message.to_string_lossy().into_owned())
}

impl MarshallerInterface for DefaultMarshaller {
    fn marshall(&self, values: &[(Vec<u8>, Value)]) -> Result<Marshalled, Throwable> {
        let mut serialized = Vec::new();
        let mut failed = Vec::new();
        for (id, value) in values {
            match try_serialize(value) {
                Ok(data) => serialized.push((id.clone(), data)),
                Err(thrown) if self.throw_on_serialization_failure => {
                    return Err(PhpException::thrown(
                        "ValueError",
                        thrown.message.to_string_lossy().into_owned(),
                    ));
                }
                Err(_) => failed.push(id.clone()),
            }
        }
        Ok((serialized, failed))
    }

    fn unmarshall(&self, value: &[u8]) -> Result<Value, Throwable> {
        if value == b"b:0;" {
            return Ok(Value::Bool(false));
        }
        if value == b"N;" {
            return Ok(Value::Null);
        }
        if value.get(1).is_some_and(|&c| c != b':') {
            return Err(PhpException::thrown(
                "RuntimeException",
                "Failed to unserialize values, did you forget to install the \"igbinary\" extension?",
            ));
        }
        let classes = CLASSES.read().unwrap_or_else(PoisonError::into_inner);
        let constants = ENUMS.read().unwrap_or_else(PoisonError::into_inner);
        let reader = Unserializer::new(&classes, &constants).allow_all();
        // the warnings go to the error handler, which may throw
        let Some(unserialized) = reader
            .unserialize(value)
            .map_err(|thrown| Arc::new(thrown) as Throwable)?
        else {
            // error_get_last(): the warning of the failed unserialize(),
            // read again without the error handler
            let (_, errors) = error_handler::collect(|| reader.unserialize(value));
            let message = errors.last().map_or_else(
                || "Failed to unserialize values.".to_owned(),
                |e| String::from_utf8_lossy(e.message.as_bytes()).into_owned(),
            );
            return Err(PhpException::thrown("DomainException", message));
        };
        if let Some(class) = incomplete_class(&unserialized) {
            return Err(PhpException::thrown(
                "DomainException",
                format!("Class not found: {class}"),
            ));
        }
        Ok(unserialized)
    }
}

/// The class of the first object PHP could not find.
fn incomplete_class(value: &Value) -> Option<String> {
    match value {
        Value::Array(array) => array.iter().find_map(|(_, v)| incomplete_class(v)),
        Value::Object(object) => {
            let properties = object.properties();
            if object.class() == "__PHP_Incomplete_Class" {
                return Some(
                    properties
                        .get(&php2rs_compatibility_tools::value::Key::from(
                            "__PHP_Incomplete_Class_Name",
                        ))
                        .and_then(Value::to_php_string)
                        .map_or_else(String::new, |s| {
                            String::from_utf8_lossy(s.as_bytes()).into_owned()
                        }),
                );
            }
            properties.iter().find_map(|(_, v)| incomplete_class(v))
        }
        _ => None,
    }
}

/// The value a pool marshalls for what it stores: a wrapper is the object
/// of class `"\xA9"` with its `__serialize()` array.
pub(crate) fn pack(packed: &Packed) -> Value {
    match packed {
        Packed::Value(value) => value.clone(),
        Packed::Wrapped(wrapper) => {
            Value::new_object(GenericObject::new(WRAPPER_CLASS, wrapper.serialize()))
        }
    }
}

/// PHP's bytes for a value [`pack`] gave: the wrapper's class name is the
/// byte `0xA9` (php-value writes it in UTF-8).
pub(crate) fn php_bytes(serialized: &[u8]) -> Vec<u8> {
    let utf8 = format!("O:{}:\"{WRAPPER_CLASS}\":", WRAPPER_CLASS.len());
    match serialized.strip_prefix(utf8.as_bytes()) {
        Some(rest) => {
            let mut out = b"O:1:\"".to_vec();
            out.extend_from_slice(value_wrapper::CLASS);
            out.extend_from_slice(b"\":");
            out.extend_from_slice(rest);
            out
        }
        None => serialized.to_vec(),
    }
}

/// The inverse of [`php_bytes`].
pub(crate) fn from_php_bytes(bytes: &[u8]) -> Vec<u8> {
    let mut php = b"O:1:\"".to_vec();
    php.extend_from_slice(value_wrapper::CLASS);
    php.extend_from_slice(b"\":");
    match bytes.strip_prefix(php.as_slice()) {
        Some(rest) => {
            let mut out = format!("O:{}:\"{WRAPPER_CLASS}\":", WRAPPER_CLASS.len()).into_bytes();
            out.extend_from_slice(rest);
            out
        }
        None => bytes.to_vec(),
    }
}

/// The inverse of [`pack`]: `None` for a malformed wrapper.
pub(crate) fn unpack(value: Value) -> Option<Packed> {
    if let Value::Object(object) = &value
        && object.class() == WRAPPER_CLASS
    {
        return ValueWrapper::unserialize(&object.properties()).map(Packed::Wrapped);
    }
    Some(Packed::Value(value))
}

/// A `PhpArray` of what `marshall()` gave, keyed by id (`assertSame()`
/// on upstream's array).
pub fn to_array(serialized: &[(Vec<u8>, PhpString)]) -> PhpArray {
    serialized
        .iter()
        .map(|(id, s)| (PhpString::from(id.clone()), Value::String(s.clone())))
        .collect()
}

/// `DefaultMarshaller::class`.
pub const DEFAULT_MARSHALLER: &str = "Symfony\\Component\\Cache\\Marshaller\\DefaultMarshaller";

/// `MarshallerInterface::class`.
pub const MARSHALLER_INTERFACE: &str = "Symfony\\Component\\Cache\\Marshaller\\MarshallerInterface";

/// A marshaller as a PHP object (a container service), given to the pools
/// made from the container.
#[derive(Debug, Clone)]
pub struct MarshallerObject(pub std::sync::Arc<dyn MarshallerInterface>);

impl php2rs_compatibility_tools::value::PhpObject for MarshallerObject {
    fn class(&self) -> &str {
        DEFAULT_MARSHALLER
    }

    fn properties(&self) -> php2rs_compatibility_tools::value::PhpArray {
        php2rs_compatibility_tools::value::PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(DEFAULT_MARSHALLER)
            || class.eq_ignore_ascii_case(MARSHALLER_INTERFACE)
    }
}
