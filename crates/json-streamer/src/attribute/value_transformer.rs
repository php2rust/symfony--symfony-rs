//! Port of symfony/json-streamer Attribute/ValueTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Attribute/ValueTransformer.php

use php2rs_compatibility_tools::value::{Key, Value};
use symfony_php_classes::Attribute;

use crate::mapping::ValueTransformerRef;
use crate::php::Closure;
use crate::{Error, Result};

/// The attribute's class.
pub const CLASS: &str = "Symfony\\Component\\JsonStreamer\\Attribute\\ValueTransformer";

/// `#[ValueTransformer($streamToNative, $nativeToStream)]`: a callable or
/// a `PropertyValueTransformerInterface` service id for each direction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueTransformer {
    stream_to_native: Option<ValueTransformerRef>,
    native_to_stream: Option<ValueTransformerRef>,
}

/// A callable becomes its closure; any other value stays a service id.
fn transformer(value: Option<&Value>) -> Result<Option<ValueTransformerRef>> {
    let Some(value) = value.filter(|v| v.is_truthy()) else {
        return Ok(None);
    };
    if let Some(closure) = Closure::from_callable(value) {
        return Ok(Some(ValueTransformerRef::Closure(closure)));
    }
    match value {
        Value::String(id) => Ok(Some(ValueTransformerRef::Service(
            id.to_string_lossy().into_owned(),
        ))),
        other => Err(Error::php(php2rs_compatibility_tools::value::Thrown::new(
            "TypeError",
            format!(
                "{CLASS}::__construct(): Argument must be of type callable|string|null, {} given",
                other.debug_type()
            ),
            0,
        ))),
    }
}

impl ValueTransformer {
    /// `new ValueTransformer($streamToNative, $nativeToStream)`.
    ///
    /// # Errors
    ///
    /// `LogicException` when neither is given.
    pub fn new(stream_to_native: Option<&Value>, native_to_stream: Option<&Value>) -> Result<Self> {
        if !stream_to_native.is_some_and(Value::is_truthy)
            && !native_to_stream.is_some_and(Value::is_truthy)
        {
            return Err(Error::logic(
                "#[ValueTransformer] attribute must declare either $streamToNative or $nativeToStream.",
            ));
        }
        Ok(Self {
            stream_to_native: transformer(stream_to_native)?,
            native_to_stream: transformer(native_to_stream)?,
        })
    }

    /// `newInstance()` of the attribute: its positional or named
    /// arguments.
    ///
    /// # Errors
    ///
    /// As [`ValueTransformer::new`].
    pub fn from_attribute(attribute: &Attribute) -> Result<Self> {
        let argument = |index: i64, name: &str| {
            attribute
                .arguments
                .get(&Key::Int(index))
                .or_else(|| attribute.arguments.get(&Key::from(name)))
        };
        Self::new(argument(0, "streamToNative"), argument(1, "nativeToStream"))
    }

    /// `getStreamToNative()`.
    pub const fn stream_to_native(&self) -> Option<&ValueTransformerRef> {
        self.stream_to_native.as_ref()
    }

    /// `getNativeToStream()`.
    pub const fn native_to_stream(&self) -> Option<&ValueTransformerRef> {
        self.native_to_stream.as_ref()
    }
}
