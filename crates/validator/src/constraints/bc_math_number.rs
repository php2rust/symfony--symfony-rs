//! Port of Symfony\Component\Validator\Constraints\BcMathNumberTrait.php:
//! a numeric limit as a `BcMath\Number`, so that its comparison with
//! another one keeps the arbitrary precision; and PHP's own comparison of a
//! `BcMath\Number` with any value.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/BcMathNumberTrait.php

use std::cmp::Ordering;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::bcmath::BcNumber;
use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::numeric::{float_to_int, is_numeric};

/// The most digits a plain notation can have: PHP's default memory limit.
const MAX_LENGTH: i64 = 128 << 20;

/// `$value` when it is a `BcMath\Number`.
fn as_number(value: &Value) -> Option<&BcNumber> {
    match value {
        Value::Object(object) => object.downcast_ref(),
        _ => None,
    }
}

/// `$value instanceof \BcMath\Number`.
pub(crate) fn is_bc_math_number(value: &Value) -> bool {
    as_number(value).is_some()
}

/// `toBcMathNumber($value)`: a number that `BcMath\Number` cannot
/// represent, such as INF, and any other value are returned unchanged.
pub(crate) fn to_bc_math_number(value: Value) -> Value {
    let numeric = match &value {
        Value::Int(_) => true,
        Value::Float(f) => f.is_finite(),
        Value::String(s) => is_numeric(s.as_bytes()),
        _ => false,
    };
    if !numeric {
        return value;
    }
    let text = value.to_php_string().unwrap_or_default();
    BcNumber::parse(&to_plain_decimal_notation(text.as_bytes())).map_or(value, Value::new_object)
}

/// `toPlainDecimalNotation($number)`: rewrites the exponent notation, such
/// as "1.0E-7" to "0.0000001".
fn to_plain_decimal_notation(number: &[u8]) -> Vec<u8> {
    let Some((sign, integer, fraction, exponent)) = split_exponent_notation(number) else {
        return number.to_vec();
    };

    let digits = [integer, fraction].concat();
    let point = i64::try_from(integer.len())
        .unwrap_or(i64::MAX)
        .saturating_add(exponent);
    let zeros = |count: i64| vec![b'0'; usize::try_from(count).unwrap_or(0)];
    let length = i64::try_from(digits.len()).unwrap_or(i64::MAX);

    // PHP ends with "Allowed memory size exhausted"; here the number stays
    // as it is.
    if point.saturating_abs() > MAX_LENGTH {
        return number.to_vec();
    }

    if point >= length {
        return [sign, &digits, &zeros(point - length)].concat();
    }

    let mut plain = if point <= 0 {
        [b"0.".as_slice(), &zeros(point.saturating_neg()), &digits].concat()
    } else {
        let (before, after) = digits.split_at(usize::try_from(point).unwrap_or(0));
        [before, b".", after].concat()
    };
    // the trailing zeros of the mantissa would show up in violation messages
    while plain.last() == Some(&b'0') {
        plain.pop();
    }
    while plain.last() == Some(&b'.') {
        plain.pop();
    }
    [sign, &plain].concat()
}

/// The sign, the digits before and after the point, and the exponent.
type Parts<'a> = (&'a [u8], &'a [u8], &'a [u8], i64);

/// `/^([+-]?)(\d*)(?:\.(\d*))?[eE]([+-]?\d+)$/`.
fn split_exponent_notation(number: &[u8]) -> Option<Parts<'_>> {
    let e = number.iter().position(|b| matches!(b, b'e' | b'E'))?;
    let (mantissa, exponent) = (&number[..e], &number[e + 1..]);
    // `$` also matches before a last newline
    let exponent = exponent.strip_suffix(b"\n").unwrap_or(exponent);
    let sign_length = usize::from(matches!(mantissa.first(), Some(b'+' | b'-')));
    let (sign, mantissa) = mantissa.split_at(sign_length);
    let mut parts = mantissa.splitn(2, |b| *b == b'.');
    let integer = parts.next().unwrap_or_default();
    let fraction = parts.next().unwrap_or_default();
    let digits = |text: &[u8]| text.iter().all(u8::is_ascii_digit);
    let (negative, magnitude) = match exponent.first()? {
        b'-' => (true, &exponent[1..]),
        b'+' => (false, &exponent[1..]),
        _ => (false, exponent),
    };
    if !digits(integer) || !digits(fraction) || magnitude.is_empty() || !digits(magnitude) {
        return None;
    }
    // An `(int)` cast; a finite number has a small exponent, or only zeros
    // as digits.
    let magnitude = magnitude.iter().fold(0_i64, |n, d| {
        n.saturating_mul(10).saturating_add(i64::from(d - b'0'))
    });
    let exponent = if negative { -magnitude } else { magnitude };
    Some((sign, integer, fraction, exponent))
}

/// PHP's comparison of two values of which one is a `BcMath\Number`:
/// `None` when no one is. A pair that PHP cannot compare is
/// `Comparison::Uncomparable` (every operator is then false).
fn compare(value1: &Value, value2: &Value) -> Option<Comparison> {
    let ordering = match (as_number(value1), as_number(value2)) {
        (Some(number), _) => compare_with(number, value2),
        (None, Some(number)) => compare_with(number, value1).map(Ordering::reverse),
        (None, None) => return None,
    };
    Some(ordering.map_or(Comparison::Uncomparable, Comparison::Ordered))
}

/// The answer of [`compare`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Comparison {
    Ordered(Ordering),
    Uncomparable,
}

/// `$number <=> $other`, as PHP 8.4.27 answers.
fn compare_with(number: &BcNumber, other: &Value) -> Option<Ordering> {
    let int = |int: i64| BcNumber::parse(int.to_string().as_bytes());
    let other = match other {
        Value::Null => return Some(Ordering::Greater),
        Value::Bool(value) => int(i64::from(*value))?,
        Value::Int(value) => int(*value)?,
        // PHP truncates a float to an int
        Value::Float(value) => {
            const LIMIT: f64 = 9_223_372_036_854_775_808.0;
            if !(-LIMIT..LIMIT).contains(value) {
                return None;
            }
            int(float_to_int(*value))?
        }
        Value::String(text) => BcNumber::parse(text.as_bytes())?,
        other => as_number(other)?.clone(),
    };
    Some(number.compare(&other))
}

/// `$value1 < $value2` when one of them is a `BcMath\Number`.
pub(crate) fn less(value1: &Value, value2: &Value) -> Option<bool> {
    compare(value1, value2).map(|answer| answer == Comparison::Ordered(Ordering::Less))
}

/// `$value1 <= $value2` when one of them is a `BcMath\Number`.
pub(crate) fn less_or_equal(value1: &Value, value2: &Value) -> Option<bool> {
    compare(value1, value2).map(|answer| {
        matches!(
            answer,
            Comparison::Ordered(Ordering::Less | Ordering::Equal)
        )
    })
}

/// `$value1 == $value2`.
pub(crate) fn equal(value1: &Value, value2: &Value) -> bool {
    compare(value1, value2).map_or_else(
        || loose_equals(value1, value2),
        |answer| answer == Comparison::Ordered(Ordering::Equal),
    )
}
