//! Port of Symfony\Component\Serializer\Normalizer\NumberNormalizer.php:
//! a `BcMath\Number` (php-value's `BcNumber`) or a `\GMP`
//! ([`crate::php::gmp::Gmp`]) as its string and back.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/NumberNormalizer.php

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::bcmath::BcNumber;

use super::date_time_zone_normalizer::deserialization_path;
use super::{DenormalizerInterface, NormalizerInterface, SupportedTypes, SupportedTypesInterface};
use crate::exception::Error;
use crate::php::gmp::Gmp;
use crate::{Context, Result, SerializerComponent, php};

/// `\GMP::class`.
const GMP: &str = Gmp::CLASS;

/// `NumberNormalizer`.
#[derive(Debug, Default, Clone, Copy)]
pub struct NumberNormalizer;

fn is_number(data: &Value) -> bool {
    php::value_instance_of(data, BcNumber::CLASS) || php::value_instance_of(data, GMP)
}

/// `\in_array($type, [Number::class, \GMP::class], true)`.
fn is_supported_type(ty: &str) -> bool {
    ty == BcNumber::CLASS || ty == GMP
}

/// `createNotNormalizableValueException($type, $data, $context,
/// $previous)`.
fn not_normalizable(ty: &str, data: &Value, context: &Context) -> Error {
    let message = if ty == GMP {
        "The data must be a \"string\" representing an integer, or an \"int\"."
    } else {
        "The data must be a \"string\" representing a decimal number, or an \"int\"."
    };
    Error::for_unexpected_data_type(
        message,
        data,
        &["string", "int"],
        deserialization_path(context).as_deref(),
        true,
    )
}

impl SupportedTypesInterface for NumberNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![
            (BcNumber::CLASS.to_owned(), Some(true)),
            (GMP.to_owned(), Some(true)),
        ]
    }
}

impl NormalizerInterface for NumberNormalizer {
    fn normalize(&self, data: &Value, _format: Option<&str>, _context: &Context) -> Result<Value> {
        if !is_number(data) {
            return Err(Error::invalid_argument(format!(
                "The data must be an instance of \"{}\" or \"{GMP}\".",
                BcNumber::CLASS
            )));
        }

        php2rs_compatibility_tools::value::ops::to_string(data)
            .map(Value::String)
            .map_err(Error::php)
    }

    fn supports_normalization(
        &self,
        data: &Value,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(is_number(data))
    }
}

impl DenormalizerInterface for NumberNormalizer {
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        _format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        if !is_supported_type(ty) {
            return Err(Error::invalid_argument(format!(
                "Only \"{}\" and \"{GMP}\" types are supported.",
                BcNumber::CLASS
            )));
        }

        if !matches!(data, Value::String(_) | Value::Int(_)) {
            return Err(not_normalizable(ty, &data, context));
        }

        let created = if ty == GMP {
            Gmp::new(&data).map(Gmp::value)
        } else {
            BcNumber::new(&data).map(Value::new_object)
        };
        match created {
            Ok(number) => Ok(number),
            Err(e) if e.class == "ValueError" => {
                Err(not_normalizable(ty, &data, context).with_previous(Error::php(e)))
            }
            Err(e) => Err(Error::php(e)),
        }
    }

    fn supports_denormalization(
        &self,
        data: &Value,
        ty: &str,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(is_supported_type(ty) && !data.is_null())
    }
}

impl SerializerComponent for NumberNormalizer {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Normalizer\\NumberNormalizer".to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }
}
