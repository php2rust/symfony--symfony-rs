//! Port of Symfony\Component\Serializer\Normalizer\BackedEnumNormalizer.php:
//! a backed enum case to its value and back.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/BackedEnumNormalizer.php

use php2rs_compatibility_tools::value::object::{EnumCase, EnumFromError, backed_enum_from};
use php2rs_compatibility_tools::value::{Thrown, Value};
use symfony_type_info::{TypeIdentifier, class_table};

use super::date_time_zone_normalizer::deserialization_path;
use super::{DenormalizerInterface, NormalizerInterface, SupportedTypes, SupportedTypesInterface};
use crate::exception::{Class, Error, NotNormalizable};
use crate::{Context, Result, SerializerComponent, php};

/// `BackedEnumNormalizer::ALLOW_INVALID_VALUES`: if true, an invalid
/// value denormalizes to `null`.
pub const ALLOW_INVALID_VALUES: &str = "allow_invalid_values";

/// `\BackedEnum::class`.
const BACKED_ENUM: &str = "BackedEnum";

/// `BackedEnumNormalizer`. The enums it denormalizes into are the ones
/// given to [`php::register_enum`].
#[derive(Debug, Default, Clone, Copy)]
pub struct BackedEnumNormalizer;

impl BackedEnumNormalizer {
    /// `new BackedEnumNormalizer()`.
    pub const fn new() -> Self {
        Self
    }
}

/// `$data instanceof \BackedEnum`: the case's value.
fn backed_value(data: &Value) -> Option<&Value> {
    let object = data.as_object()?;
    if !php::instance_of(object, BACKED_ENUM) {
        return None;
    }
    object.downcast_ref::<EnumCase>().and_then(EnumCase::value)
}

/// `$case->value` as `sprintf('%s%s%1$s', ...)` prints it: a string in
/// double quotes.
fn print_case_value(value: &Value) -> String {
    match value {
        Value::String(s) => format!("\"{}\"", s.to_string_lossy()),
        other => php2rs_compatibility_tools::value::ops::to_string(other)
            .map_or_else(|_| String::new(), |s| s.to_string_lossy().into_owned()),
    }
}

impl SupportedTypesInterface for BackedEnumNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![(BACKED_ENUM.to_owned(), Some(true))]
    }
}

impl NormalizerInterface for BackedEnumNormalizer {
    fn normalize(&self, data: &Value, _format: Option<&str>, _context: &Context) -> Result<Value> {
        backed_value(data)
            .cloned()
            .ok_or_else(|| Error::invalid_argument("The data must belong to a backed enumeration."))
    }

    fn supports_normalization(
        &self,
        data: &Value,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(backed_value(data).is_some())
    }
}

impl DenormalizerInterface for BackedEnumNormalizer {
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        _format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        if !php::is_subclass_of(ty, BACKED_ENUM) {
            return Err(Error::invalid_argument(
                "The data must belong to a backed enumeration.",
            ));
        }

        let allow_invalid_values =
            php::non_null(context, ALLOW_INVALID_VALUES).is_some_and(Value::is_truthy);
        let path = deserialization_path(context);

        if !matches!(data, Value::Int(_) | Value::String(_)) {
            if allow_invalid_values {
                return Ok(Value::Null);
            }
            return Err(Error::for_unexpected_data_type(
                format!(
                    "The data is neither an integer nor a string, you should pass an integer or a string that can be parsed as an enumeration case of type {ty}."
                ),
                &data,
                &["int", "string"],
                path.as_deref(),
                true,
            ));
        }

        let cases = php::enum_cases(ty).unwrap_or_default();
        let is_fractional = matches!(data, Value::String(_))
            && php::is_numeric(&data)
            && php2rs_compatibility_tools::value::ops::to_float(&data).fract() != 0.0
            && class_table::enum_backing_type(ty) == Some(TypeIdentifier::Int);
        let error = match backed_enum_from(ty, &cases, &data) {
            _ if is_fractional => EnumFromError::TypeError(String::new()),
            Some(Ok(case)) => return Ok(Value::Object(case)),
            Some(Err(error)) => error,
            None => EnumFromError::TypeError(format!("{ty}::from() is not a backed enum")),
        };
        if allow_invalid_values {
            return Ok(Value::Null);
        }

        let previous = Error::php(Thrown::new(error.class(), error.message(), 0));
        let backing_type = match class_table::enum_backing_type(ty) {
            Some(TypeIdentifier::Int) => "int",
            _ => "string",
        };

        if matches!(error, EnumFromError::TypeError(_)) || data.debug_type() != backing_type {
            return Err(Error::for_unexpected_data_type(
                format!("The data must be of type {backing_type}"),
                &data,
                &[backing_type],
                path.as_deref(),
                true,
            )
            .with_previous(previous));
        }

        let expected_values: Vec<String> = cases
            .iter()
            .filter_map(|case| {
                case.downcast_ref::<EnumCase>()?
                    .value()
                    .map(print_case_value)
            })
            .collect();

        Err(Error::new(
            Class::NotNormalizableValue(NotNormalizable {
                current_type: Some(data.debug_type()),
                expected_types: None,
                path,
                use_message_for_user: true,
            }),
            format!(
                "The data must be one of the following values: {}",
                expected_values.join(", ")
            ),
        )
        .with_previous(previous))
    }

    fn supports_denormalization(
        &self,
        _data: &Value,
        ty: &str,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(php::is_subclass_of(ty, BACKED_ENUM))
    }
}

impl SerializerComponent for BackedEnumNormalizer {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Normalizer\\BackedEnumNormalizer".to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }
}
