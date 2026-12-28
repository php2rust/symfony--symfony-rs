//! Port of Symfony\Component\VarDumper\Tests\Caster\IntlCasterTest.php
//! (`#[RequiresPhpExtension('intl')]`: the `intl` feature). As upstream,
//! the expected dumps read the objects' own getters;
//! `tests/data/intl_dumps.json` pins what PHP 8.4.27 on ICU 78.3 dumps for the same
//! objects (`oracle/recorders/var_dumper_intl.php`).
//!
//! Upstream: symfony/var-dumper Tests/Caster/IntlCasterTest.php

#![cfg(feature = "intl")]

use std::fmt::Write as _;

use php2rs_compatibility_tools::value::{Object, Value};
use php2rs_rustfony_var_dumper::intl_objects::{
    IntlCalendarObject, IntlDateFormatterObject, IntlTimeZoneObject, MessageFormatterObject,
    NumberFormatterObject,
};
use php2rs_rustfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;

fn assert_dump_equals(expected: &str, data: &Value) {
    VarDumperTestTrait::new().assert_dump_equals(&Value::from(expected), data, 0, "");
}

/// `$this->getDump($value)`.
fn get_dump(value: &Value) -> String {
    let dump = VarDumperTestTrait::new().get_dump(value, None, 0).unwrap();
    String::from_utf8_lossy(&dump).into_owned()
}

fn object(value: impl php2rs_compatibility_tools::value::PhpObject) -> Value {
    Value::Object(std::sync::Arc::new(value))
}

fn obj(value: &Value) -> &Object {
    value.as_object().unwrap()
}

/// `$c->$method(...$arguments)`.
fn call(c: &Value, method: &str, arguments: &[Value]) -> Value {
    obj(c).call_method(method, arguments).unwrap().unwrap()
}

/// `"$value"`: PHP's string interpolation.
fn s(value: &Value) -> String {
    String::from_utf8_lossy(&php2rs_compatibility_tools::value::ops::to_string(value).unwrap())
        .into_owned()
}

/// `$c->$method()` interpolated.
fn get(c: &Value, method: &str) -> String {
    s(&call(c, method, &[]))
}

/// `$value ? 'true' : 'false'`.
fn bool_text(value: &Value) -> &'static str {
    if value.is_truthy() { "true" } else { "false" }
}

#[test]
fn testMessageFormatter() {
    let var = object(MessageFormatterObject::new("en", "Hello {name}"));

    let expected = "MessageFormatter {
  locale: \"en\"
  pattern: \"Hello {name}\"
}";
    assert_dump_equals(expected, &var);
}

#[test]
fn testCastNumberFormatter() {
    let var = object(NumberFormatterObject::new("en", 1).unwrap());

    let attribute = |n: i64| call(&var, "getAttribute", &[Value::Int(n)]);
    let text_attribute = |n: i64| s(&call(&var, "getTextAttribute", &[Value::Int(n)]));
    let symbol = |n: i64| s(&call(&var, "getSymbol", &[Value::Int(n)]));
    // number_format($var->getAttribute(\NumberFormatter::ROUNDING_INCREMENT), 1)
    let rounding_increment = format!(
        "{:.1}",
        php2rs_compatibility_tools::value::ops::to_float(&attribute(12))
    );
    let attributes = [
        ("PARSE_INT_ONLY", s(&attribute(0))),
        ("GROUPING_USED", s(&attribute(1))),
        ("DECIMAL_ALWAYS_SHOWN", s(&attribute(2))),
        ("MAX_INTEGER_DIGITS", s(&attribute(3))),
        ("MIN_INTEGER_DIGITS", s(&attribute(4))),
        ("INTEGER_DIGITS", s(&attribute(5))),
        ("MAX_FRACTION_DIGITS", s(&attribute(6))),
        ("MIN_FRACTION_DIGITS", s(&attribute(7))),
        ("FRACTION_DIGITS", s(&attribute(8))),
        ("MULTIPLIER", s(&attribute(9))),
        ("GROUPING_SIZE", s(&attribute(10))),
        ("ROUNDING_MODE", s(&attribute(11))),
        ("ROUNDING_INCREMENT", rounding_increment),
        ("FORMAT_WIDTH", get_dump(&attribute(13))),
        ("PADDING_POSITION", s(&attribute(14))),
        ("SECONDARY_GROUPING_SIZE", s(&attribute(15))),
        ("SIGNIFICANT_DIGITS_USED", s(&attribute(16))),
        ("MIN_SIGNIFICANT_DIGITS", get_dump(&attribute(17))),
        ("MAX_SIGNIFICANT_DIGITS", get_dump(&attribute(18))),
        ("LENIENT_PARSE", s(&attribute(19))),
    ];
    let text_attributes = [
        ("POSITIVE_PREFIX", format!("\"{}\"", text_attribute(0))),
        ("POSITIVE_SUFFIX", format!("\"{}\"", text_attribute(1))),
        ("NEGATIVE_PREFIX", format!("\"{}\"", text_attribute(2))),
        ("NEGATIVE_SUFFIX", format!("\"{}\"", text_attribute(3))),
        ("PADDING_CHARACTER", format!("\"{}\"", text_attribute(4))),
        ("CURRENCY_CODE", format!("\"{}\"", text_attribute(5))),
        (
            "DEFAULT_RULESET",
            bool_text(&call(&var, "getTextAttribute", &[Value::Int(6)])).to_owned(),
        ),
        (
            "PUBLIC_RULESETS",
            bool_text(&call(&var, "getTextAttribute", &[Value::Int(7)])).to_owned(),
        ),
    ];
    let symbols = [
        "DECIMAL_SEPARATOR_SYMBOL",
        "GROUPING_SEPARATOR_SYMBOL",
        "PATTERN_SEPARATOR_SYMBOL",
        "PERCENT_SYMBOL",
        "ZERO_DIGIT_SYMBOL",
        "DIGIT_SYMBOL",
        "MINUS_SIGN_SYMBOL",
        "PLUS_SIGN_SYMBOL",
        "CURRENCY_SYMBOL",
        "INTL_CURRENCY_SYMBOL",
        "MONETARY_SEPARATOR_SYMBOL",
        "EXPONENTIAL_SYMBOL",
        "PERMILL_SYMBOL",
        "PAD_ESCAPE_SYMBOL",
        "INFINITY_SYMBOL",
        "NAN_SYMBOL",
        "SIGNIFICANT_DIGIT_SYMBOL",
        "MONETARY_GROUPING_SEPARATOR_SYMBOL",
    ];

    let mut expected = format!(
        "NumberFormatter {{\n  locale: \"{}\"\n  pattern: \"{}\"\n  attributes: {{\n",
        get(&var, "getLocale"),
        get(&var, "getPattern")
    );
    for (name, value) in attributes {
        writeln!(expected, "    {name}: {value}").unwrap();
    }
    expected.push_str("  }\n  text_attributes: {\n");
    for (name, value) in text_attributes {
        writeln!(expected, "    {name}: {value}").unwrap();
    }
    expected.push_str("  }\n  symbols: {\n");
    for (n, name) in (0..).zip(symbols) {
        writeln!(expected, "    {name}: \"{}\"", symbol(n)).unwrap();
    }
    expected.push_str("  }\n}");
    assert_dump_equals(&expected, &var);
}

#[test]
fn testCastIntlTimeZoneWithDST() {
    let var = object(IntlTimeZoneObject::create_time_zone("America/Los_Angeles").unwrap());

    let expected = format!(
        "IntlTimeZone {{
  display_name: \"{}\"
  id: \"{}\"
  raw_offset: {}
  dst_savings: {}
}}",
        get(&var, "getDisplayName"),
        get(&var, "getID"),
        get(&var, "getRawOffset"),
        get(&var, "getDSTSavings"),
    );
    assert_dump_equals(&expected, &var);
}

#[test]
fn testCastIntlTimeZoneWithoutDST() {
    let var = object(IntlTimeZoneObject::create_time_zone("Asia/Bangkok").unwrap());

    let expected = format!(
        "IntlTimeZone {{
  display_name: \"{}\"
  id: \"{}\"
  raw_offset: {}
}}",
        get(&var, "getDisplayName"),
        get(&var, "getID"),
        get(&var, "getRawOffset"),
    );
    assert_dump_equals(&expected, &var);
}

/// The dump of a calendar, indented by `indent`; `with_dst` as upstream's
/// `$expectedTimeZone->useDaylightTime()`.
fn calendar_dump(calendar: &Value, indent: &str, with_dst: bool) -> String {
    let time_zone = call(calendar, "getTimeZone", &[]);
    let dst = if with_dst {
        format!(
            "\n{indent}    dst_savings: {}",
            get(&time_zone, "getDSTSavings")
        )
    } else {
        String::new()
    };
    format!(
        "IntlGregorianCalendar {{
{indent}  type: \"{}\"
{indent}  first_day_of_week: {}
{indent}  minimal_days_in_first_week: {}
{indent}  repeated_wall_time_option: {}
{indent}  skipped_wall_time_option: {}
{indent}  time: {}.0
{indent}  in_daylight_time: {}
{indent}  is_lenient: {}
{indent}  time_zone: IntlTimeZone {{
{indent}    display_name: \"{}\"
{indent}    id: \"{}\"
{indent}    raw_offset: {}{dst}
{indent}  }}
{indent}}}",
        get(calendar, "getType"),
        get(calendar, "getFirstDayOfWeek"),
        get(calendar, "getMinimalDaysInFirstWeek"),
        get(calendar, "getRepeatedWallTimeOption"),
        get(calendar, "getSkippedWallTimeOption"),
        get(calendar, "getTime"),
        bool_text(&call(calendar, "inDaylightTime", &[])),
        bool_text(&call(calendar, "isLenient", &[])),
        get(&time_zone, "getDisplayName"),
        get(&time_zone, "getID"),
        get(&time_zone, "getRawOffset"),
    )
}

#[test]
fn testCastIntlCalendar() {
    let var = object(
        IntlCalendarObject::create_instance(Some("America/Los_Angeles"), Some("en")).unwrap(),
    );

    let expected = calendar_dump(&var, "", true);
    assert_dump_equals(&expected, &var);
}

/// `normalizeNarrowNoBreakSpaceCharacter()`.
fn normalize_narrow_no_break_space_character(input: &str) -> String {
    input.replace('\u{202F}', "\\u{202F}")
}

#[test]
fn testCastDateFormatter() {
    let var = object(IntlDateFormatterObject::new(Some("en"), 0, 0, None, None, None).unwrap());

    let time_zone = call(&var, "getTimeZone", &[]);
    let with_dst = call(&time_zone, "useDaylightTime", &[]).is_truthy();
    let time_zone_dst = if with_dst {
        format!("\n    dst_savings: {}", get(&time_zone, "getDSTSavings"))
    } else {
        String::new()
    };
    let calendar_object = call(&var, "getCalendarObject", &[]);

    let expected = format!(
        "IntlDateFormatter {{
  locale: \"{}\"
  pattern: \"{}\"
  calendar: {}
  time_zone_id: \"{}\"
  time_type: {}
  date_type: {}
  calendar_object: {}
  time_zone: IntlTimeZone {{
    display_name: \"{}\"
    id: \"{}\"
    raw_offset: {}{time_zone_dst}
  }}
}}",
        get(&var, "getLocale"),
        normalize_narrow_no_break_space_character(&get(&var, "getPattern")),
        get(&var, "getCalendar"),
        get(&var, "getTimeZoneId"),
        get(&var, "getTimeType"),
        get(&var, "getDateType"),
        calendar_dump(&calendar_object, "  ", with_dst),
        get(&time_zone, "getDisplayName"),
        get(&time_zone, "getID"),
        get(&time_zone, "getRawOffset"),
    );
    assert_dump_equals(&expected, &var);
}

/// The dumps PHP 8.4.27 on ICU 78.3 writes for the same objects
/// (`tests/data/intl_dumps.json`), the calendars' time and whether it is in
/// daylight saving time aside.
#[test]
fn recorded_dumps() {
    let recorded: serde_json::Value =
        serde_json::from_str(include_str!("data/intl_dumps.json")).unwrap();
    let cases = [
        (
            "message_formatter",
            object(MessageFormatterObject::new("en", "Hello {name}")),
        ),
        (
            "number_formatter",
            object(NumberFormatterObject::new("en", 1).unwrap()),
        ),
        (
            "time_zone_dst",
            object(IntlTimeZoneObject::create_time_zone("America/Los_Angeles").unwrap()),
        ),
        (
            "time_zone",
            object(IntlTimeZoneObject::create_time_zone("Asia/Bangkok").unwrap()),
        ),
        (
            "calendar",
            object(
                IntlCalendarObject::create_instance(Some("America/Los_Angeles"), Some("en"))
                    .unwrap(),
            ),
        ),
        (
            "date_formatter",
            object(
                IntlDateFormatterObject::new(Some("en"), 0, 0, Some("UTC"), None, None).unwrap(),
            ),
        ),
    ];
    for (name, value) in cases {
        let dump = get_dump(&value);
        let dump = dump
            .lines()
            .map(|line| {
                let indent = &line[..line.len() - line.trim_start().len()];
                if line.trim_start().starts_with("time: ") {
                    format!("{indent}time: TIME")
                } else if line.trim_start().starts_with("in_daylight_time: ") {
                    format!("{indent}in_daylight_time: DST")
                } else {
                    line.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let want = recorded[name].as_str().unwrap();
        assert_eq!(dump, want.trim_end_matches('\n'), "{name}");
    }
}
