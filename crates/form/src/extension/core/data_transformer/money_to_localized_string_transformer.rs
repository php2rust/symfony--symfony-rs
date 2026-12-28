//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\MoneyToLocalizedStringTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/MoneyToLocalizedStringTransformer.php

use php2rs_compatibility_tools::intl_format::NumberFormatter;
use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::numeric::{Number, float_to_int, float_to_string};

use super::number_to_localized_string_transformer::{
    NumberToLocalizedStringTransformer, cast_parsed_value, divide, multiply, number_value, numeric,
    significant_digits,
};
use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;

/// `(float) \PHP_INT_MAX`.
const INT_LIMIT: f64 = 9.223_372_036_854_776e18;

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

impl MoneyToLocalizedStringTransformer {
    /// `number` (`amount` times the divisor) without the rounding error of
    /// the multiplication.
    fn without_rounding_error(&self, number: Number, amount: Number, integer: bool) -> Number {
        let float = number.as_f64();
        if float.abs() < 1e15 {
            // keep 15 significant digits to avoid rounding errors, similar to bcmul()
            return Number::Float(significant_digits(float));
        }
        if integer && matches!(number, Number::Float(_)) {
            let rounded = if float > 0.0 {
                float.ceil()
            } else {
                float.floor()
            };
            let quotient = divide(Number::Float(rounded), Number::Int(self.divisor));
            if number_value(quotient).identical(&number_value(amount)) {
                return Number::Float(rounded);
            }
        }
        number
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
        let amount = match self.inner.reverse_number(value, cast_parsed_value)? {
            Value::Int(int) => Number::Int(int),
            Value::Float(float) => Number::Float(float),
            other => return Ok(other),
        };
        let mut number = multiply(amount, Number::Int(self.divisor));
        let integer = self.input == "integer";
        if self.divisor != 1 {
            number = self.without_rounding_error(number, amount, integer);
        }
        if !integer {
            return Ok(Value::Float(number.as_f64()));
        }
        match number {
            Number::Int(int) => Ok(Value::Int(int)),
            Number::Float(float) if (-INT_LIMIT..INT_LIMIT).contains(&float) => {
                Ok(Value::Int(float_to_int(float)))
            }
            Number::Float(float) => Err(Error::transformation_failed(format!(
                "Cannot cast \"{}\" to an integer. Try setting the input to \"float\" instead.",
                float_to_string(float)
            ))),
        }
    }
}
