//! Port of Symfony\Component\Serializer\Normalizer\UidNormalizer.php:
//! an `AbstractUid` as its canonical, base 58, base 32 or RFC 4122 string,
//! and back with the class's `fromString()`.
//!
//! A uid is any PHP object that is an `AbstractUid` (its `__toString()`,
//! `toBase58()`, `toBase32()` and `toRfc4122()` methods), and a uid class
//! gives `fromString()` with [`php::register_static_method`]: feature
//! `uid` declares symfony/uid's classes (`crate::uid`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/UidNormalizer.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::date_time_zone_normalizer::deserialization_path;
use super::{DenormalizerInterface, NormalizerInterface, SupportedTypes, SupportedTypesInterface};
use crate::exception::Error;
use crate::mapping::array_merge;
use crate::{Context, Result, SerializerComponent, php};

/// `UidNormalizer::NORMALIZATION_FORMAT_KEY`.
pub const NORMALIZATION_FORMAT_KEY: &str = "uid_normalization_format";
/// `UidNormalizer::NORMALIZATION_FORMAT_CANONICAL`.
pub const NORMALIZATION_FORMAT_CANONICAL: &str = "canonical";
/// `UidNormalizer::NORMALIZATION_FORMAT_BASE58`.
pub const NORMALIZATION_FORMAT_BASE58: &str = "base58";
/// `UidNormalizer::NORMALIZATION_FORMAT_BASE32`.
pub const NORMALIZATION_FORMAT_BASE32: &str = "base32";
/// `UidNormalizer::NORMALIZATION_FORMAT_RFC4122`.
pub const NORMALIZATION_FORMAT_RFC4122: &str = "rfc4122";
/// `UidNormalizer::NORMALIZATION_FORMAT_RFC9562`.
pub const NORMALIZATION_FORMAT_RFC9562: &str = NORMALIZATION_FORMAT_RFC4122;
/// `UidNormalizer::NORMALIZATION_FORMATS`.
pub const NORMALIZATION_FORMATS: [&str; 4] = [
    NORMALIZATION_FORMAT_CANONICAL,
    NORMALIZATION_FORMAT_BASE58,
    NORMALIZATION_FORMAT_BASE32,
    NORMALIZATION_FORMAT_RFC4122,
];

/// `AbstractUid::class`.
pub const ABSTRACT_UID: &str = "Symfony\\Component\\Uid\\AbstractUid";

/// `UidNormalizer`.
#[derive(Debug, Clone)]
pub struct UidNormalizer {
    default_context: PhpArray,
}

impl Default for UidNormalizer {
    fn default() -> Self {
        Self::new(&PhpArray::new())
    }
}

impl UidNormalizer {
    /// `new UidNormalizer($defaultContext)`.
    pub fn new(default_context: &PhpArray) -> Self {
        let mut defaults = PhpArray::new();
        defaults.insert(
            NORMALIZATION_FORMAT_KEY,
            Value::from(NORMALIZATION_FORMAT_CANONICAL),
        );
        Self {
            default_context: array_merge(&defaults, default_context),
        }
    }
}

impl SupportedTypesInterface for UidNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![(ABSTRACT_UID.to_owned(), Some(true))]
    }
}

impl NormalizerInterface for UidNormalizer {
    fn normalize(&self, data: &Value, _format: Option<&str>, context: &Context) -> Result<Value> {
        let format = php::option(context, &self.default_context, NORMALIZATION_FORMAT_KEY)
            .cloned()
            .unwrap_or(Value::Null);
        let method = match &format {
            Value::String(s) => match s.as_bytes() {
                b"canonical" => None,
                b"base58" => Some("toBase58"),
                b"base32" => Some("toBase32"),
                b"rfc4122" => Some("toRfc4122"),
                _ => return Err(invalid_format(&format)),
            },
            _ => return Err(invalid_format(&format)),
        };
        let Some(method) = method else {
            // `(string) $data`
            return php2rs_compatibility_tools::value::ops::to_string(data)
                .map(Value::String)
                .map_err(Error::php);
        };
        let Some(object) = data.as_object() else {
            return Err(Error::php(php2rs_compatibility_tools::value::Thrown::new(
                "Error",
                format!(
                    "Call to a member function {method}() on {}",
                    data.debug_type()
                ),
                0,
            )));
        };
        object
            .call_method(method, &[])
            .unwrap_or_else(|| {
                Err(php2rs_compatibility_tools::value::Thrown::new(
                    "Error",
                    format!("Call to undefined method {}::{method}()", object.class()),
                    0,
                ))
            })
            .map_err(Error::php)
    }

    fn supports_normalization(
        &self,
        data: &Value,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(php::value_instance_of(data, ABSTRACT_UID))
    }
}

/// `The "%s" format is not valid.`
fn invalid_format(format: &Value) -> Error {
    let format = php2rs_compatibility_tools::value::ops::to_string(format)
        .map_or_else(|_| String::new(), |s| s.to_string_lossy().into_owned());
    Error::logic(format!("The \"{format}\" format is not valid."))
}

impl DenormalizerInterface for UidNormalizer {
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        _format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        let mut arguments = PhpArray::new();
        arguments.insert(Key::Int(0), data.clone());
        match php::call_static(ty, "fromString", &arguments) {
            Ok(uid) => Ok(uid),
            Err(thrown)
                if php::is_a(&thrown.class, "InvalidArgumentException")
                    || php::is_a(&thrown.class, "TypeError") =>
            {
                Err(Error::for_unexpected_data_type(
                    format!("The data is not a valid \"{ty}\" string representation."),
                    &data,
                    &["string"],
                    deserialization_path(context).as_deref(),
                    true,
                ))
            }
            Err(thrown) => Err(Error::php(thrown)),
        }
    }

    fn supports_denormalization(
        &self,
        _data: &Value,
        ty: &str,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(php::is_subclass_of(ty, ABSTRACT_UID))
    }
}

impl SerializerComponent for UidNormalizer {
    fn default_context(&self) -> Option<PhpArray> {
        Some(self.default_context.clone())
    }

    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Normalizer\\UidNormalizer".to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }
}
