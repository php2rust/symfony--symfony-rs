//! Port of symfony/json-streamer ValueTransformer/StringToDateTimeValueTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer ValueTransformer/StringToDateTimeValueTransformer.php

use std::sync::Once;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_type_info::Type;

use super::ValueTransformerInterface;
use super::value_transformer_interface::class_deprecated;
use crate::transformer::PropertyValueTransformerInterface;
use crate::transformer::date_time_value_object_transformer::{parse, php_trim, string_option};
use crate::{Error, Result};

/// `StringToDateTimeValueTransformer` (deprecated since 8.1).
#[derive(Debug, Clone, Copy)]
pub struct StringToDateTimeValueTransformer(());

impl StringToDateTimeValueTransformer {
    /// `StringToDateTimeValueTransformer::FORMAT_KEY`.
    pub const FORMAT_KEY: &'static str = "date_time_format";

    /// `new StringToDateTimeValueTransformer()`.
    pub fn new() -> Self {
        static ONCE: Once = Once::new();
        class_deprecated(&ONCE, "StringToDateTimeValueTransformer");
        Self(())
    }
}

impl Default for StringToDateTimeValueTransformer {
    fn default() -> Self {
        Self::new()
    }
}

impl PropertyValueTransformerInterface for StringToDateTimeValueTransformer {
    fn transform(&self, value: &Value, options: &PhpArray) -> Result<Value> {
        let text = match value {
            Value::String(s) if !php_trim(&s.to_string_lossy()).is_empty() => {
                s.to_string_lossy().into_owned()
            }
            _ => {
                return Err(Error::invalid_argument(
                    "The JSON value is either not an string, or an empty string, or null; you should pass a string that can be parsed with the passed format or a valid DateTime string.",
                ));
            }
        };
        let format = string_option(options, Self::FORMAT_KEY);
        parse(&text, format.as_deref(), None)
            .map(Value::new_object)
            .map_err(Error::invalid_argument)
    }

    fn stream_value_type(&self) -> Type {
        Type::string()
    }
}

impl ValueTransformerInterface for StringToDateTimeValueTransformer {}
