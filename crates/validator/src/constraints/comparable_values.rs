//! Port of Symfony\Component\Validator\Constraints\ComparableValuesTrait.php:
//! which values an ordered comparison is meaningful for.
//!
//! PHP compares values of different kinds in arbitrary ways: an array is
//! greater than any number, and `"abc"` is greater than `"5"`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/ComparableValuesTrait.php

use std::mem;

use php2rs_compatibility_tools::value::Value;

use crate::constraints::range::{is_date_time, value_is_numeric};

/// `isNumber($value)`.
fn is_number(value: &Value) -> bool {
    match value {
        Value::Int(_) | Value::Float(_) => true,
        Value::Object(object) => ["GMP", "BcMath\\Number", "Decimal\\Decimal"]
            .iter()
            .any(|class| object.class() == *class || object.instance_of(class)),
        _ => false,
    }
}

/// A string, or an object with `__toString()`.
fn is_text(value: &Value) -> bool {
    match value {
        Value::String(_) => true,
        Value::Object(object) => object.is_stringable(),
        _ => false,
    }
}

/// `canBeCompared($value1, $value2)`.
pub fn can_be_compared(value1: &Value, value2: &Value) -> bool {
    if is_date_time(value1) || is_date_time(value2) {
        return is_date_time(value1) && is_date_time(value2);
    }

    if is_number(value1) || is_number(value2) {
        return [value1, value2]
            .into_iter()
            .all(|value| is_number(value) || value_is_numeric(value));
    }

    match (value1, value2) {
        (Value::String(_), Value::String(_)) => {
            value_is_numeric(value1) == value_is_numeric(value2)
        }
        (Value::String(_), _) | (_, Value::String(_)) => is_text(value1) && is_text(value2),
        // gettype($value1) === gettype($value2)
        _ => mem::discriminant(value1) == mem::discriminant(value2),
    }
}
