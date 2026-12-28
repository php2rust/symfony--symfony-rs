//! Port of symfony/json-streamer ValueTransformer/DateTimeToStringValueTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer ValueTransformer/DateTimeToStringValueTransformer.php

use std::sync::Once;

use php2rs_compatibility_tools::date::object::date_of;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_type_info::Type;

use super::ValueTransformerInterface;
use super::value_transformer_interface::class_deprecated;
use crate::transformer::PropertyValueTransformerInterface;
use crate::transformer::date_time_value_object_transformer::{RFC3339, string_option};
use crate::{Error, Result};

/// `DateTimeToStringValueTransformer` (deprecated since 8.1).
#[derive(Debug, Clone, Copy)]
pub struct DateTimeToStringValueTransformer(());

impl DateTimeToStringValueTransformer {
    /// `DateTimeToStringValueTransformer::FORMAT_KEY`.
    pub const FORMAT_KEY: &'static str = "date_time_format";

    /// `new DateTimeToStringValueTransformer()`.
    pub fn new() -> Self {
        static ONCE: Once = Once::new();
        class_deprecated(&ONCE, "DateTimeToStringValueTransformer");
        Self(())
    }
}

impl Default for DateTimeToStringValueTransformer {
    fn default() -> Self {
        Self::new()
    }
}

impl PropertyValueTransformerInterface for DateTimeToStringValueTransformer {
    fn transform(&self, value: &Value, options: &PhpArray) -> Result<Value> {
        let Some(date) = date_of(value) else {
            return Err(Error::invalid_argument(
                "The native value must implement the \"\\DateTimeInterface\".",
            ));
        };
        let format = string_option(options, Self::FORMAT_KEY);
        Ok(Value::from(
            date.format(format.as_deref().unwrap_or(RFC3339)),
        ))
    }

    fn stream_value_type(&self) -> Type {
        Type::string()
    }
}

impl ValueTransformerInterface for DateTimeToStringValueTransformer {}
