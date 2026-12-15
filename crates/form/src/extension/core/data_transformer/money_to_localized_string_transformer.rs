//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\MoneyToLocalizedStringTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/MoneyToLocalizedStringTransformer.php

use php_intl_format::NumberFormatter;
use php_value::Value;
use php_value::numeric::{Number, float_to_int, float_to_string, numeric_value};

use super::number_to_localized_string_transformer::{
    NumberToLocalizedStringTransformer, divide, multiply, number_value, numeric,
};
use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;

/// `MoneyToLocalizedStringTransformer`: an amount (divided by the
/// divisor) and the text the locale writes for it.
#[derive(Debug, Clone)]
pub struct MoneyToLocalizedStringTransformer {
    inner: NumberToLocalizedStringTransformer,
    divisor: i64,
    input: String,
}

impl MoneyToLocalizedStringTransformer {
    /// `new MoneyToLocalizedStringTransformer($scale, $grouping,
    /// $roundingMode, $divisor, $locale, $input)`: `None` is PHP's `null`
    /// (scale 2, grouping, divisor 1); `rounding_mode` `None` is the
    /// default, `ROUND_HALFUP`; `input` `None` is `'float'`.
    pub fn new(
        scale: Option<i64>,
        grouping: Option<bool>,
        rounding_mode: Option<i32>,
        divisor: Option<i64>,
        locale: Option<&str>,
        input: Option<&str>,
    ) -> Self {
        Self {
            inner: NumberToLocalizedStringTransformer::new(
                Some(scale.unwrap_or(2)),
                Some(grouping.unwrap_or(true)),
                Some(rounding_mode.unwrap_or(NumberFormatter::ROUND_HALFUP)),
                locale,
            ),
            divisor: divisor.unwrap_or(1),
            input: input.unwrap_or("float").to_owned(),
        }
    }
}

impl DataTransformerInterface for MoneyToLocalizedStringTransformer {
    fn transform(&self, value: &Value) -> Result<Value, Error> {
        let empty =
            matches!(value, Value::Null) || matches!(value, Value::String(s) if s.is_empty());
        if !empty && self.divisor != 1 {
            let number = numeric(value)
                .ok_or_else(|| Error::transformation_failed("Expected a numeric."))?;
            let divided = divide(number, Number::Int(self.divisor));
            return self.inner.transform_number(&number_value(divided));
        }
        self.inner.transform_number(value)
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        let number = match self.inner.reverse_number(value, true)? {
            Value::Int(int) => Number::Int(int),
            Value::Float(float) => Number::Float(float),
            other => return Ok(other),
        };
        let text = match multiply(number, Number::Int(self.divisor)) {
            Number::Int(int) => int.to_string(),
            Number::Float(float) => float_to_string(float),
        };
        let parsed = numeric_value(text.as_bytes()).unwrap_or(Number::Int(0));
        if self.input != "integer" {
            return Ok(Value::Float(parsed.as_f64()));
        }
        if let Number::Float(float) = parsed
            && !(-9.223_372_036_854_776e18..=9.223_372_036_854_776e18).contains(&float)
        {
            return Err(Error::transformation_failed(format!(
                "Cannot cast \"{text}\" to an integer. Try setting the input to \"float\" instead."
            )));
        }
        Ok(Value::Int(match parsed {
            Number::Int(int) => int,
            Number::Float(float) => float_to_int(float),
        }))
    }
}
