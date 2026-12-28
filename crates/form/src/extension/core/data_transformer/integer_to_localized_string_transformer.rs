//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\IntegerToLocalizedStringTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/IntegerToLocalizedStringTransformer.php

use php2rs_compatibility_tools::intl_format::NumberFormatter;
use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::numeric::{Number, float_to_string};

use super::number_to_localized_string_transformer::{NumberToLocalizedStringTransformer, symbol};
use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;

/// `castParsedValue()`: a float is not an integer.
fn integer_value(value: Number) -> Result<Number, Error> {
    if let Number::Float(float) = value {
        return Err(Error::transformation_failed(format!(
            "The value \"{}\" is not a valid integer.",
            float_to_string(float)
        )));
    }
    Ok(value)
}

/// `IntegerToLocalizedStringTransformer`: an integer and the text the
/// locale writes for it.
#[derive(Debug, Clone)]
pub struct IntegerToLocalizedStringTransformer {
    inner: NumberToLocalizedStringTransformer,
}

impl IntegerToLocalizedStringTransformer {
    /// `new IntegerToLocalizedStringTransformer($grouping, $roundingMode,
    /// $locale)`: `None` is PHP's `null` (no grouping, `ROUND_HALFUP`).
    /// [`Default`] is the constructor without arguments.
    pub fn new(grouping: Option<bool>, rounding_mode: Option<i32>, locale: Option<&str>) -> Self {
        Self {
            inner: NumberToLocalizedStringTransformer::new(
                Some(0),
                grouping,
                rounding_mode,
                locale,
            ),
        }
    }
}

impl Default for IntegerToLocalizedStringTransformer {
    /// `new IntegerToLocalizedStringTransformer()`: no grouping,
    /// `ROUND_DOWN`.
    fn default() -> Self {
        Self::new(Some(false), Some(NumberFormatter::ROUND_DOWN), None)
    }
}

impl DataTransformerInterface for IntegerToLocalizedStringTransformer {
    fn transform(&self, value: &Value) -> Result<Value, Error> {
        self.inner.transform_number(value)
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        let decimal_separator = symbol(
            &self.inner.number_formatter()?,
            NumberFormatter::DECIMAL_SEPARATOR_SYMBOL,
        )?;
        if let Value::String(text) = value {
            let text = text.to_string_lossy();
            if text.contains(decimal_separator.as_str()) {
                return Err(Error::transformation_failed(format!(
                    "The value \"{text}\" is not a valid integer."
                )));
            }
        }
        self.inner.reverse_number(value, integer_value)
    }
}
