//! Port of Symfony\Component\Validator\Constraints\DivisibleBy.php and
//! DivisibleByValidator.php: the value is a multiple of `value`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/DivisibleBy.php Constraints/DivisibleByValidator.php

use php2rs_compatibility_tools::value::numeric::numeric_value;
use php2rs_compatibility_tools::value::{Number, Value};

use crate::constraints::abstract_comparison::{comparison_constraint, comparison_validator};
use crate::exception::Error;

comparison_constraint!(
    /// `DivisibleBy`.
    DivisibleBy,
    "Symfony\\Component\\Validator\\Constraints\\DivisibleBy",
    "This value should be a multiple of {{ compared_value }}.",
    errors[NOT_DIVISIBLE_BY = "6d99d6c3-1464-4ccf-bdc7-14d083cf455c"]
);

/// `abs($value)` of a value that `is_numeric()`, `None` for any other.
fn abs(value: &Value) -> Option<Number> {
    let number = match value {
        Value::Int(i) => Number::Int(*i),
        Value::Float(f) => Number::Float(*f),
        Value::String(s) => numeric_value(s.as_bytes())?,
        _ => return None,
    };
    Some(match number {
        // abs(PHP_INT_MIN) is a float.
        #[expect(
            clippy::cast_precision_loss,
            reason = "PHP's abs(PHP_INT_MIN) is the float 2^63"
        )]
        Number::Int(i) => i
            .checked_abs()
            .map_or(Number::Float(-(i as f64)), Number::Int),
        Number::Float(f) => Number::Float(f.abs()),
    })
}

#[expect(clippy::cast_precision_loss, reason = "PHP's int to float conversion")]
fn to_float(number: Number) -> f64 {
    match number {
        Number::Int(i) => i as f64,
        Number::Float(f) => f,
    }
}

/// `sprintf('%.12e', $number)`: only compared with another such string,
/// so the exponent's form does not matter.
fn exponential(number: f64) -> String {
    format!("{number:.12e}")
}

/// `DivisibleByValidator::compareValues()`.
fn compare_values(value1: &Value, value2: &Value) -> Result<bool, Error> {
    let Some(dividend) = abs(value1) else {
        return Err(Error::unexpected_value(value1, "numeric"));
    };
    let Some(divisor) = abs(value2) else {
        return Err(Error::unexpected_value(value2, "numeric"));
    };
    if !to_float(dividend).is_finite() || !to_float(divisor).is_finite() || to_float(divisor) == 0.0
    {
        return Ok(false);
    }
    if let (Number::Int(dividend), Number::Int(divisor)) = (dividend, divisor) {
        return Ok(dividend % divisor == 0);
    }
    let (dividend, divisor_float) = (to_float(dividend), to_float(divisor));
    let remainder = dividend % divisor_float;
    if remainder == 0.0 {
        return Ok(true);
    }
    if let Number::Float(divisor) = divisor {
        let quotient = dividend / divisor;
        let rounded = quotient.round();
        return Ok(exponential(quotient) == exponential(rounded));
    }
    Ok(exponential(divisor_float) == exponential(remainder))
}

comparison_validator!(
    /// `DivisibleByValidator`.
    DivisibleByValidator,
    DivisibleBy::NOT_DIVISIBLE_BY,
    compare_values
);
