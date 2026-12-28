//! Port of symfony/json-streamer Transformer/UuidValueObjectTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Transformer/UuidValueObjectTransformer.php

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use symfony_type_info::Type;
use symfony_uid::Uuid;
use symfony_uid::value::{Uid, UidValue};

use super::{ValueObjectTransformerInterface, uid};
use crate::exception::Previous;
use crate::{Error, Result};

/// `UuidValueObjectTransformer`: a `Symfony\Component\Uid\Uuid` to a string
/// and back.
#[derive(Debug, Clone, Copy, Default)]
pub struct UuidValueObjectTransformer;

impl UuidValueObjectTransformer {
    /// `FORMAT_KEY`.
    pub const FORMAT_KEY: &'static str = uid::FORMAT_KEY;
    /// `FORMAT_CANONICAL`.
    pub const FORMAT_CANONICAL: &'static str = "canonical";
    /// `FORMAT_BASE58`.
    pub const FORMAT_BASE58: &'static str = "base58";
    /// `FORMAT_BASE32`.
    pub const FORMAT_BASE32: &'static str = "base32";
    /// `FORMAT_RFC4122`.
    pub const FORMAT_RFC4122: &'static str = "rfc4122";
    /// `FORMAT_RFC9562`: RFC 9562 obsoleted RFC 4122 but the format is
    /// the same.
    pub const FORMAT_RFC9562: &'static str = Self::FORMAT_RFC4122;
}

impl ValueObjectTransformerInterface for UuidValueObjectTransformer {
    fn transform(&self, object: &Value, options: &PhpArray) -> Result<Value> {
        match UidValue::of(object) {
            Some(Uid::Uuid(object)) => uid::format(&object, options),
            _ => Err(Error::invalid_argument(
                "The native value must be an instance of \"Symfony\\Component\\Uid\\Uuid\".",
            )),
        }
    }

    fn reverse_transform(&self, scalar: &Value, _options: &PhpArray) -> Result<Value> {
        let Value::String(text) = scalar else {
            return Err(Error::invalid_argument(format!(
                "The JSON value must be a string, \"{}\" given.",
                scalar.debug_type()
            )));
        };
        match Uuid::from_string(text.as_bytes()) {
            Ok(object) => Ok(UidValue::value(Uid::Uuid(object))),
            Err(error) => Err(Error::invalid_argument(format!(
                "The string \"{}\" is not a valid UUID.",
                text.to_string_lossy()
            ))
            .with_previous(Previous::Thrown(Thrown::new(
                error.class().name(),
                error.message(),
                0,
            )))),
        }
    }

    fn stream_value_type(&self) -> Type {
        Type::string()
    }

    fn value_object_class_name(&self) -> &'static str {
        "Symfony\\Component\\Uid\\Uuid"
    }

    fn class(&self) -> &'static str {
        "Symfony\\Component\\JsonStreamer\\Transformer\\UuidValueObjectTransformer"
    }
}
