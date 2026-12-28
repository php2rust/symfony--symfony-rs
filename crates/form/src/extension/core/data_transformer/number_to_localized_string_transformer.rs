//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\NumberToLocalizedStringTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/NumberToLocalizedStringTransformer.php

use php2rs_compatibility_tools::intl_format::{Number as IntlNumber, NumberFormatter};
use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::numeric::{Number, numeric_value};

use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;
use crate::php;

/// `NumberToLocalizedStringTransformer`: a number and the text the
/// locale writes for it.
#[derive(Debug, Clone, Default)]
pub struct NumberToLocalizedStringTransformer {
    scale: Option<i64>,
    pub(crate) grouping: bool,
    pub(crate) rounding_mode: i32,
    locale: Option<String>,
}

impl NumberToLocalizedStringTransformer {
    /// `new NumberToLocalizedStringTransformer($scale, $grouping,
    /// $roundingMode, $locale)`: `None` is PHP's `null` (no grouping,
    /// `ROUND_HALFUP`).
    pub fn new(
        scale: Option<i64>,
        grouping: Option<bool>,
        rounding_mode: Option<i32>,
        locale: Option<&str>,
    ) -> Self {
        Self {
            scale,
            grouping: grouping.unwrap_or(false),
            rounding_mode: rounding_mode.unwrap_or(NumberFormatter::ROUND_HALFUP),
            locale: locale.map(str::to_owned),
        }
    }

    /// `getNumberFormatter()`.
    pub(crate) fn number_formatter(&self) -> Result<NumberFormatter, Error> {
        let locale = self
            .locale
            .clone()
            .unwrap_or_else(php2rs_compatibility_tools::intl::Locale::get_default);
        let mut formatter = NumberFormatter::new(Some(&locale), NumberFormatter::DECIMAL)
            .map_err(php::intl_error)?;
        if let Some(scale) = self.scale {
            formatter
                .set_attribute(NumberFormatter::FRACTION_DIGITS, IntlNumber::Int(scale))
                .map_err(php::intl_error)?;
        }
        formatter
            .set_attribute(
                NumberFormatter::ROUNDING_MODE,
                IntlNumber::Int(i64::from(self.rounding_mode)),
            )
            .map_err(php::intl_error)?;
        formatter
            .set_attribute(
                NumberFormatter::GROUPING_USED,
                IntlNumber::Int(i64::from(self.grouping)),
            )
            .map_err(php::intl_error)?;
        Ok(formatter)
    }

    /// `transform()` of a number, as the subclasses call it.
    pub(crate) fn transform_number(&self, value: &Value) -> Result<Value, Error> {
        let number = match value {
            Value::Null => return Ok(Value::string("")),
            Value::String(s) if s.is_empty() => return Ok(Value::string("")),
            _ => {
                numeric(value).ok_or_else(|| Error::transformation_failed("Expected a numeric."))?
            }
        };
        let formatter = self.number_formatter()?;
        let text = formatter
            .format(intl_number(number), NumberFormatter::TYPE_DEFAULT)
            .map_err(php::intl_error)?;
        let Some(text) = text.filter(|_| formatter.get_error_code() <= 0) else {
            return Err(Error::transformation_failed(formatter.get_error_message()));
        };
        // Convert non-breaking and narrow non-breaking spaces to normal ones
        Ok(Value::string(text.replace(['\u{a0}', '\u{202f}'], " ")))
    }

    /// `reverseTransform()`, with the class's `castParsedValue()`.
    pub(crate) fn reverse_number(
        &self,
        value: &Value,
        cast_parsed_value: impl FnOnce(Number) -> Result<Number, Error>,
    ) -> Result<Value, Error> {
        let text = match value {
            Value::Null => return Ok(Value::Null),
            Value::String(s) => s.to_string_lossy().into_owned(),
            _ => return Err(Error::transformation_failed("Expected a string.")),
        };
        if text.is_empty() {
            return Ok(Value::Null);
        }
        let formatter = self.number_formatter()?;
        let group_sep = symbol(&formatter, NumberFormatter::GROUPING_SEPARATOR_SYMBOL)?;
        let dec_sep = symbol(&formatter, NumberFormatter::DECIMAL_SEPARATOR_SYMBOL)?;
        check_nan(&text, &formatter)?;
        let mut text = text;
        if dec_sep != "." && (!self.grouping || group_sep != ".") {
            text = text.replace('.', &dec_sep);
        }
        if dec_sep != "," && (!self.grouping || group_sep != ",") {
            text = text.replace(',', &dec_sep);
        }
        // If the value is in exponential notation with a negative exponent, we end up with a float value too
        let ty = if text.contains(dec_sep.as_str()) || text.to_ascii_lowercase().contains("e-") {
            NumberFormatter::TYPE_DOUBLE
        } else {
            NumberFormatter::TYPE_INT64
        };
        let mut position = 0;
        let result = formatter
            .parse(&text, ty, Some(&mut position))
            .map_err(php::intl_error)?;
        if formatter.get_error_code() > 0 {
            let mut error = Error::transformation_failed(formatter.get_error_message());
            error.code = i64::from(formatter.get_error_code());
            return Err(error);
        }
        let result = match result {
            Some(IntlNumber::Int(i)) => Number::Int(i),
            Some(IntlNumber::Float(f)) => Number::Float(f),
            None => Number::Int(0),
        };
        if at_least_int_max(result) {
            return Err(infinity());
        }
        let result = cast_parsed_value(result)?;
        let position = php::byte_offset_to_chars(&text, position);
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
        // NumberFormatter::parse() does not round
        Ok(self.round(result))
    }

    /// `round()`: the number rounded to the scale in the rounding mode.
    fn round(&self, number: Number) -> Value {
        match (number, self.scale) {
            (Number::Float(float), Some(scale)) => number_value(round_scaled(
                Number::Float(float),
                pow10(scale),
                self.rounding_mode,
            )),
            _ => number_value(number),
        }
    }
}

/// `(float) \sprintf('%.15H', $number)`: 15 significant digits.
pub(crate) fn significant_digits(number: f64) -> f64 {
    format!("{number:.14e}").parse().unwrap_or(number)
}

/// The body of the transformers' `round()`: `$number` times `$roundingCoef`
/// rounded in the mode, then divided again.
pub(crate) fn round_scaled(number: Number, coef: Number, rounding_mode: i32) -> Number {
    let shifted = multiply(number, coef).as_f64();
    // a float has 15 significant digits, so a shifted number of 1e15 or more has no decimals left to round
    if shifted.abs() >= 1e15 {
        return match (coef, number) {
            (Number::Int(1), Number::Float(float)) => Number::Int(
                php2rs_compatibility_tools::value::numeric::float_to_int(float),
            ),
            _ => number,
        };
    }
    // keep 15 significant digits to avoid rounding errors, similar to bcmul()
    let shifted = significant_digits(shifted);
    let towards = |ceil: bool| {
        if ceil {
            shifted.ceil()
        } else {
            shifted.floor()
        }
    };
    let rounded = match rounding_mode {
        NumberFormatter::ROUND_CEILING => towards(true),
        NumberFormatter::ROUND_FLOOR => towards(false),
        NumberFormatter::ROUND_UP => towards(shifted > 0.0),
        NumberFormatter::ROUND_DOWN => towards(shifted <= 0.0),
        NumberFormatter::ROUND_HALFEVEN => php::round_half(shifted, php::PHP_ROUND_HALF_EVEN),
        NumberFormatter::ROUND_HALFDOWN => php::round_half(shifted, php::PHP_ROUND_HALF_DOWN),
        _ => php::round_half(shifted, php::PHP_ROUND_HALF_UP),
    };
    match coef {
        Number::Int(1) => Number::Int(php2rs_compatibility_tools::value::numeric::float_to_int(
            rounded,
        )),
        coef => Number::Float(rounded / coef.as_f64()),
    }
}

/// PHP's `$a * $b`: an int while it fits.
pub(crate) fn multiply(a: Number, b: Number) -> Number {
    match (a, b) {
        (Number::Int(a), Number::Int(b)) => a.checked_mul(b).map_or_else(
            || Number::Float(Number::Int(a).as_f64() * Number::Int(b).as_f64()),
            Number::Int,
        ),
        (a, b) => Number::Float(a.as_f64() * b.as_f64()),
    }
}

/// PHP's `$a / $b` (`b` not zero): an int when it divides exactly.
pub(crate) fn divide(a: Number, b: Number) -> Number {
    match (a, b) {
        (Number::Int(a), Number::Int(b)) if a.checked_rem(b) == Some(0) => a.checked_div(b).map_or(
            Number::Float(Number::Int(a).as_f64() / Number::Int(b).as_f64()),
            Number::Int,
        ),
        (a, b) => Number::Float(a.as_f64() / b.as_f64()),
    }
}

/// `10 ** $scale`: an int while it fits, else a float.
pub(crate) fn pow10(scale: i64) -> Number {
    if let Ok(exponent) = u32::try_from(scale)
        && let Some(power) = 10_i64.checked_pow(exponent)
    {
        return Number::Int(power);
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "PHP's pow() of a float exponent"
    )]
    Number::Float(10_f64.powf(scale as f64))
}

/// `\is_float($result) && ($result >= PHP_INT_MAX || $result <=
/// -PHP_INT_MAX)`: with ext-intl, an integer overflow is an error or a
/// float.
#[expect(
    clippy::cast_precision_loss,
    reason = "PHP compares a float with (float) PHP_INT_MAX"
)]
pub(crate) fn at_least_int_max(number: Number) -> bool {
    match number {
        Number::Int(_) => false,
        Number::Float(f) => f >= i64::MAX as f64 || f <= -(i64::MAX as f64),
    }
}

/// The error of a number that is too large.
pub(crate) fn infinity() -> Error {
    Error::transformation_failed("I don't have a clear idea what infinity looks like.")
}

/// Refuses a text with the locale's symbol for "not a number", in any
/// case.
pub(crate) fn check_nan(text: &str, formatter: &NumberFormatter) -> Result<(), Error> {
    let nan = symbol(formatter, NumberFormatter::NAN_SYMBOL)?;
    if text.to_lowercase().contains(&nan.to_lowercase()) {
        return Err(Error::transformation_failed(
            "\"NaN\" is not a valid number.",
        ));
    }
    Ok(())
}

/// The intl number of a PHP number.
pub(crate) const fn intl_number(number: Number) -> IntlNumber {
    match number {
        Number::Int(i) => IntlNumber::Int(i),
        Number::Float(f) => IntlNumber::Float(f),
    }
}

/// `castParsedValue()`: an int that a float holds exactly becomes the
/// float.
#[expect(clippy::cast_precision_loss, reason = "PHP's (float) cast")]
#[expect(clippy::cast_possible_truncation, reason = "PHP's (int) cast")]
#[expect(
    clippy::unnecessary_wraps,
    reason = "a subclass's castParsedValue() can fail"
)]
pub(crate) fn cast_parsed_value(value: Number) -> Result<Number, Error> {
    if let Number::Int(int) = value {
        let float = int as f64;
        if float < i64::MAX as f64 && float > i64::MIN as f64 && int == float as i64 {
            return Ok(Number::Float(float));
        }
    }
    Ok(value)
}

pub(crate) fn number_value(number: Number) -> Value {
    match number {
        Number::Int(i) => Value::Int(i),
        Number::Float(f) => Value::Float(f),
    }
}

/// `$formatter->getSymbol($symbol)`.
pub(crate) fn symbol(formatter: &NumberFormatter, symbol: i32) -> Result<String, Error> {
    Ok(formatter
        .get_symbol(symbol)
        .map_err(php::intl_error)?
        .unwrap_or_default())
}

/// A value as `is_numeric()` sees it.
pub(crate) fn numeric(value: &Value) -> Option<Number> {
    match value {
        Value::Int(i) => Some(Number::Int(*i)),
        Value::Float(f) => Some(Number::Float(*f)),
        Value::String(s) => numeric_value(s.as_bytes()),
        _ => None,
    }
}

impl DataTransformerInterface for NumberToLocalizedStringTransformer {
    fn transform(&self, value: &Value) -> Result<Value, Error> {
        self.transform_number(value)
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        self.reverse_number(value, cast_parsed_value)
    }
}
