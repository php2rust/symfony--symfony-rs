//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\PercentToLocalizedStringTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/PercentToLocalizedStringTransformer.php

use php2rs_compatibility_tools::intl_format::{Number as IntlNumber, NumberFormatter};
use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::numeric::Number;

use super::number_to_localized_string_transformer::{
    at_least_int_max, check_nan, divide, infinity, intl_number, multiply, number_value, numeric,
    pow10, round_scaled, symbol,
};
use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;
use crate::php;

/// `PercentToLocalizedStringTransformer`: a percentage (a fraction or an
/// integer) and the text the locale writes for it.
#[derive(Debug, Clone)]
#[expect(clippy::struct_excessive_bools, reason = "the PHP class's fields")]
pub struct PercentToLocalizedStringTransformer {
    scale: i64,
    fractional: bool,
    rounding_mode: i32,
    html5_format: bool,
    /// A subclass's `getNumberFormatter()`.
    number_formatter:
        Option<fn() -> Result<NumberFormatter, php2rs_compatibility_tools::intl_format::Error>>,
}

impl PercentToLocalizedStringTransformer {
    /// `PercentToLocalizedStringTransformer::FRACTIONAL`.
    pub const FRACTIONAL: &'static str = "fractional";
    /// `PercentToLocalizedStringTransformer::INTEGER`.
    pub const INTEGER: &'static str = "integer";

    /// `new PercentToLocalizedStringTransformer($scale, $type,
    /// $roundingMode, $html5Format)`: `None` is PHP's `null` or the
    /// default (`ROUND_HALFUP`, no HTML5 format).
    ///
    /// # Errors
    ///
    /// `UnexpectedTypeException` for a type that is not `'fractional'` or
    /// `'integer'`.
    pub fn new(
        scale: Option<i64>,
        ty: Option<&str>,
        rounding_mode: Option<i32>,
        html5_format: Option<bool>,
    ) -> Result<Self, Error> {
        let ty = ty.unwrap_or(Self::FRACTIONAL);
        if ty != Self::FRACTIONAL && ty != Self::INTEGER {
            return Err(Error::unexpected_type(
                &Value::string(ty),
                &[Self::FRACTIONAL, Self::INTEGER].join("\", \""),
            ));
        }
        Ok(Self {
            scale: scale.unwrap_or(0),
            fractional: ty == Self::FRACTIONAL,
            rounding_mode: rounding_mode.unwrap_or(NumberFormatter::ROUND_HALFUP),
            html5_format: html5_format.unwrap_or(false),
            number_formatter: None,
        })
    }

    /// The transformer of a subclass that overrides `getNumberFormatter()`
    /// with `number_formatter`.
    #[must_use]
    pub fn with_number_formatter(
        mut self,
        number_formatter: fn() -> Result<
            NumberFormatter,
            php2rs_compatibility_tools::intl_format::Error,
        >,
    ) -> Self {
        self.number_formatter = Some(number_formatter);
        self
    }

    /// `getNumberFormatter()`.
    fn number_formatter(&self) -> Result<NumberFormatter, Error> {
        if let Some(number_formatter) = self.number_formatter {
            return number_formatter().map_err(php::intl_error);
        }
        let locale = if self.html5_format {
            "en".to_owned()
        } else {
            php2rs_compatibility_tools::intl::Locale::get_default()
        };
        let mut formatter = NumberFormatter::new(Some(&locale), NumberFormatter::DECIMAL)
            .map_err(php::intl_error)?;
        if self.html5_format {
            formatter
                .set_attribute(NumberFormatter::GROUPING_USED, IntlNumber::Int(0))
                .map_err(php::intl_error)?;
        }
        formatter
            .set_attribute(
                NumberFormatter::FRACTION_DIGITS,
                IntlNumber::Int(self.scale),
            )
            .map_err(php::intl_error)?;
        formatter
            .set_attribute(
                NumberFormatter::ROUNDING_MODE,
                IntlNumber::Int(i64::from(self.rounding_mode)),
            )
            .map_err(php::intl_error)?;
        Ok(formatter)
    }

    /// `round()`.
    ///
    /// # Errors
    ///
    /// `TransformationFailedException` for a number that no integer holds.
    fn round(&self, number: Number) -> Result<Number, Error> {
        // shift number to maintain the correct scale during rounding
        let mut coef = pow10(self.scale);
        if self.fractional {
            coef = multiply(coef, Number::Int(100));
        }
        if matches!(coef, Number::Int(1)) && at_least_int_max(number) {
            return Err(infinity());
        }
        Ok(round_scaled(number, coef, self.rounding_mode))
    }
}

impl DataTransformerInterface for PercentToLocalizedStringTransformer {
    fn transform(&self, value: &Value) -> Result<Value, Error> {
        if matches!(value, Value::Null) {
            return Ok(Value::string(""));
        }
        let mut number =
            numeric(value).ok_or_else(|| Error::transformation_failed("Expected a numeric."))?;
        if self.fractional {
            number = multiply(number, Number::Int(100));
        }
        let formatter = self.number_formatter()?;
        let text = formatter
            .format(intl_number(number), NumberFormatter::TYPE_DEFAULT)
            .map_err(php::intl_error)?;
        match text.filter(|_| formatter.get_error_code() <= 0) {
            Some(text) => Ok(Value::string(text)),
            None => Err(Error::transformation_failed(formatter.get_error_message())),
        }
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        let Value::String(text) = value else {
            return Err(Error::transformation_failed("Expected a string."));
        };
        if text.is_empty() {
            return Ok(Value::Null);
        }
        let mut text = text.to_string_lossy().into_owned();
        let formatter = self.number_formatter()?;
        let group_sep = symbol(&formatter, NumberFormatter::GROUPING_SEPARATOR_SYMBOL)?;
        let dec_sep = symbol(&formatter, NumberFormatter::DECIMAL_SEPARATOR_SYMBOL)?;
        let grouping = !matches!(
            formatter.get_attribute(NumberFormatter::GROUPING_USED),
            None | Some(IntlNumber::Int(0))
        );
        check_nan(&text, &formatter)?;
        if dec_sep != "." && (!grouping || group_sep != ".") {
            text = text.replace('.', &dec_sep);
        }
        if dec_sep != "," && (!grouping || group_sep != ",") {
            text = text.replace(',', &dec_sep);
        }
        let ty = if text.contains(dec_sep.as_str()) || text.to_ascii_lowercase().contains("e-") {
            NumberFormatter::TYPE_DOUBLE
        } else {
            NumberFormatter::TYPE_INT64
        };
        // replace normal spaces so that the formatter can read them
        let parsed_value = text.replace(' ', "\u{a0}");
        let mut position = 0;
        let result = formatter
            .parse(&parsed_value, ty, Some(&mut position))
            .map_err(|error| match error {
                php2rs_compatibility_tools::intl_format::Error::IntlException(message) => {
                    Error::transformation_failed(message)
                }
                error => php::intl_error(error),
            })?;
        if formatter.get_error_code() > 0 {
            let mut error = Error::transformation_failed(formatter.get_error_message());
            error.code = i64::from(formatter.get_error_code());
            return Err(error);
        }
        let mut result = match result {
            Some(IntlNumber::Int(int)) => Number::Int(int),
            Some(IntlNumber::Float(float)) => Number::Float(float),
            None => Number::Int(0),
        };
        if matches!(result, Number::Float(float) if float.is_infinite()) {
            return Err(infinity());
        }
        if self.fractional {
            result = divide(result, Number::Int(100));
        }
        let position = php::byte_offset_to_chars(&parsed_value, position);
        let length = text.chars().count();
        // After parsing, position holds the index of the character where the
        // parsing stopped
        if position < length {
            // Check if there are unrecognized characters at the end of the
            // number (excluding whitespace characters)
            let remainder: String = text.chars().skip(position).collect();
            let remainder = php::trim_bytes(&remainder, b" \t\n\r\0\x0b\xc2\xa0");
            if !remainder.is_empty() {
                return Err(Error::transformation_failed(format!(
                    "The number contains unrecognized characters: \"{remainder}\"."
                )));
            }
        }
        self.round(result).map(number_value)
    }
}
