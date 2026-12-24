//! Port of Symfony\Component\VarDumper\Caster\IntlCaster.php: casts
//! `MessageFormatter`, `NumberFormatter`, `IntlTimeZone`, `IntlCalendar`
//! and `IntlDateFormatter` (this crate's [`crate::intl_objects`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Caster/IntlCaster.php

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Thrown, Value};

use super::caster::Caster;
use super::{cut_stub, enum_stub};
use crate::cloner::stub::Stub;

/// The `NumberFormatter` attributes, by name and value.
const ATTRIBUTES: &[(&str, i64)] = &[
    ("PARSE_INT_ONLY", 0),
    ("GROUPING_USED", 1),
    ("DECIMAL_ALWAYS_SHOWN", 2),
    ("MAX_INTEGER_DIGITS", 3),
    ("MIN_INTEGER_DIGITS", 4),
    ("INTEGER_DIGITS", 5),
    ("MAX_FRACTION_DIGITS", 6),
    ("MIN_FRACTION_DIGITS", 7),
    ("FRACTION_DIGITS", 8),
    ("MULTIPLIER", 9),
    ("GROUPING_SIZE", 10),
    ("ROUNDING_MODE", 11),
    ("ROUNDING_INCREMENT", 12),
    ("FORMAT_WIDTH", 13),
    ("PADDING_POSITION", 14),
    ("SECONDARY_GROUPING_SIZE", 15),
    ("SIGNIFICANT_DIGITS_USED", 16),
    ("MIN_SIGNIFICANT_DIGITS", 17),
    ("MAX_SIGNIFICANT_DIGITS", 18),
    ("LENIENT_PARSE", 19),
];

/// The `NumberFormatter` text attributes.
const TEXT_ATTRIBUTES: &[(&str, i64)] = &[
    ("POSITIVE_PREFIX", 0),
    ("POSITIVE_SUFFIX", 1),
    ("NEGATIVE_PREFIX", 2),
    ("NEGATIVE_SUFFIX", 3),
    ("PADDING_CHARACTER", 4),
    ("CURRENCY_CODE", 5),
    ("DEFAULT_RULESET", 6),
    ("PUBLIC_RULESETS", 7),
];

/// The `NumberFormatter` symbols.
const SYMBOLS: &[(&str, i64)] = &[
    ("DECIMAL_SEPARATOR_SYMBOL", 0),
    ("GROUPING_SEPARATOR_SYMBOL", 1),
    ("PATTERN_SEPARATOR_SYMBOL", 2),
    ("PERCENT_SYMBOL", 3),
    ("ZERO_DIGIT_SYMBOL", 4),
    ("DIGIT_SYMBOL", 5),
    ("MINUS_SIGN_SYMBOL", 6),
    ("PLUS_SIGN_SYMBOL", 7),
    ("CURRENCY_SYMBOL", 8),
    ("INTL_CURRENCY_SYMBOL", 9),
    ("MONETARY_SEPARATOR_SYMBOL", 10),
    ("EXPONENTIAL_SYMBOL", 11),
    ("PERMILL_SYMBOL", 12),
    ("PAD_ESCAPE_SYMBOL", 13),
    ("INFINITY_SYMBOL", 14),
    ("NAN_SYMBOL", 15),
    ("SIGNIFICANT_DIGIT_SYMBOL", 16),
    ("MONETARY_GROUPING_SEPARATOR_SYMBOL", 17),
];

/// `$c->$method(...$arguments)`.
fn call(c: &Object, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    c.call_method(method, arguments).unwrap_or_else(|| {
        Err(Thrown::new(
            "Error",
            format!("Call to undefined method {}::{method}()", c.class()),
            0,
        ))
    })
}

/// `$a += [Caster::PREFIX_VIRTUAL.$name => $value]`.
fn add(a: &mut PhpArray, name: &str, value: Value) {
    let key = Key::from_bytes(format!("{}{name}", Caster::PREFIX_VIRTUAL).as_bytes());
    if !a.contains_key(&key) {
        a.insert(key, value);
    }
}

/// `$a += [Caster::PREFIX_VIRTUAL.$name => $c->$method()]` for each.
fn add_getters(c: &Object, a: &mut PhpArray, getters: &[(&str, &str)]) -> Result<(), Thrown> {
    for (name, method) in getters {
        let value = call(c, method, &[])?;
        add(a, name, value);
    }
    Ok(())
}

/// An `EnumStub` of `$c->$method($value)` for each name.
fn enum_of(c: &Object, method: &str, names: &[(&str, i64)]) -> Result<Value, Thrown> {
    let mut values = PhpArray::new();
    for (name, value) in names {
        values.insert(*name, call(c, method, &[Value::Int(*value)])?);
    }
    Ok(enum_stub::new(values, true).to_value())
}

/// `castError()`.
fn cast_error(c: &Object, mut a: PhpArray) -> Result<PhpArray, Thrown> {
    let code = call(c, "getErrorCode", &[])?;
    if code.is_truthy() {
        add(&mut a, "error_code", code);
        add(&mut a, "error_message", call(c, "getErrorMessage", &[])?);
    }
    Ok(a)
}

/// `$c->$method()`, or a `CutStub` of it with `Caster::EXCLUDE_VERBOSE`.
fn maybe_cut(c: &Object, method: &str, filter: i64) -> Result<Value, Thrown> {
    let value = call(c, method, &[])?;
    Ok(if filter & Caster::EXCLUDE_VERBOSE != 0 {
        cut_stub::new(&value).to_value()
    } else {
        value
    })
}

/// `castMessageFormatter()`.
///
/// # Errors
///
/// What the getters threw.
pub fn cast_message_formatter(
    c: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    let Some(c) = c.as_object() else {
        return Ok(a);
    };
    add_getters(
        c,
        &mut a,
        &[("locale", "getLocale"), ("pattern", "getPattern")],
    )?;
    cast_error(c, a)
}

/// `castNumberFormatter()`.
///
/// # Errors
///
/// What the getters threw.
pub fn cast_number_formatter(
    c: &Value,
    mut a: PhpArray,
    stub: &mut Stub,
    _is_nested: bool,
    filter: i64,
) -> Result<PhpArray, Thrown> {
    let Some(c) = c.as_object() else {
        return Ok(a);
    };
    add_getters(
        c,
        &mut a,
        &[("locale", "getLocale"), ("pattern", "getPattern")],
    )?;
    if filter & Caster::EXCLUDE_VERBOSE != 0 {
        stub.cut += 3;
        return cast_error(c, a);
    }
    add(
        &mut a,
        "attributes",
        enum_of(c, "getAttribute", ATTRIBUTES)?,
    );
    add(
        &mut a,
        "text_attributes",
        enum_of(c, "getTextAttribute", TEXT_ATTRIBUTES)?,
    );
    add(&mut a, "symbols", enum_of(c, "getSymbol", SYMBOLS)?);
    cast_error(c, a)
}

/// `castIntlTimeZone()`.
///
/// # Errors
///
/// What the getters threw.
pub fn cast_intl_time_zone(
    c: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    let Some(c) = c.as_object() else {
        return Ok(a);
    };
    add_getters(
        c,
        &mut a,
        &[
            ("display_name", "getDisplayName"),
            ("id", "getID"),
            ("raw_offset", "getRawOffset"),
        ],
    )?;
    if call(c, "useDaylightTime", &[])?.is_truthy() {
        add_getters(c, &mut a, &[("dst_savings", "getDSTSavings")])?;
    }
    cast_error(c, a)
}

/// `castIntlCalendar()`.
///
/// # Errors
///
/// What the getters threw.
pub fn cast_intl_calendar(
    c: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    filter: i64,
) -> Result<PhpArray, Thrown> {
    let Some(c) = c.as_object() else {
        return Ok(a);
    };
    add_getters(
        c,
        &mut a,
        &[
            ("type", "getType"),
            ("first_day_of_week", "getFirstDayOfWeek"),
            ("minimal_days_in_first_week", "getMinimalDaysInFirstWeek"),
            ("repeated_wall_time_option", "getRepeatedWallTimeOption"),
            ("skipped_wall_time_option", "getSkippedWallTimeOption"),
            ("time", "getTime"),
            ("in_daylight_time", "inDaylightTime"),
            ("is_lenient", "isLenient"),
        ],
    )?;
    add(&mut a, "time_zone", maybe_cut(c, "getTimeZone", filter)?);
    cast_error(c, a)
}

/// `castIntlDateFormatter()`.
///
/// # Errors
///
/// What the getters threw.
pub fn cast_intl_date_formatter(
    c: &Value,
    mut a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    filter: i64,
) -> Result<PhpArray, Thrown> {
    let Some(c) = c.as_object() else {
        return Ok(a);
    };
    add_getters(
        c,
        &mut a,
        &[
            ("locale", "getLocale"),
            ("pattern", "getPattern"),
            ("calendar", "getCalendar"),
            ("time_zone_id", "getTimeZoneId"),
            ("time_type", "getTimeType"),
            ("date_type", "getDateType"),
        ],
    )?;
    add(
        &mut a,
        "calendar_object",
        maybe_cut(c, "getCalendarObject", filter)?,
    );
    add(&mut a, "time_zone", maybe_cut(c, "getTimeZone", filter)?);
    cast_error(c, a)
}
