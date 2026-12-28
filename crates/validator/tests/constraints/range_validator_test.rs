//! Port of RangeValidatorTest.php. Dates are php-date objects; the
//! `PRETTY_DATE` strings are ICU 72's `en` form.
//!
//! Upstream: symfony/validator Tests/Constraints/RangeValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::date::object::DateTime;
use php2rs_compatibility_tools::value::bcmath::BcNumber;
use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use php2rs_rustfony_validator::constraints::range::{Range, RangeOptions, RangeValidator};
use php2rs_rustfony_validator::exception::Class;
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;
use symfony_clock::MockClock;

use crate::class_def::{ClassDef, first, getter};
use crate::common::TestResult;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(RangeValidator::default()))
}

fn range(options: RangeOptions) -> Range {
    match Range::new(options) {
        Ok(range) => range,
        Err(error) => panic!("{error:?}"),
    }
}

fn text(value: &str) -> Value {
    Value::from(value)
}

#[expect(clippy::unnecessary_wraps, reason = "a given optional argument")]
fn some(value: &str) -> Option<String> {
    Some(value.to_owned())
}

/// `new \DateTimeImmutable($text)` in UTC.
fn immutable(text: &str) -> Value {
    match DateTimeImmutable::new(text, None) {
        Ok(date) => Value::new_object(date),
        Err(error) => panic!("{error:?}"),
    }
}

/// `new \DateTime($text)` in UTC.
fn mutable(text: &str) -> Value {
    match DateTimeImmutable::new(text, None) {
        Ok(date) => DateTime::object(date),
        Err(error) => panic!("{error:?}"),
    }
}

const SPACE: char = '\u{202F}';

fn pretty(date: &str) -> String {
    format!("{date}, 12:00{SPACE}AM")
}

/// `getTenToTwenty()`.
fn ten_to_twenty() -> Vec<Value> {
    vec![
        Value::Float(10.000_01),
        Value::Float(19.999_99),
        text("10.00001"),
        text("19.99999"),
        Value::Int(10),
        Value::Int(20),
        Value::Float(10.0),
        Value::Float(20.0),
    ]
}

/// `getLessThanTen()`.
fn less_than_ten() -> Vec<(Value, &'static str)> {
    vec![
        (Value::Float(9.999_99), "9.99999"),
        (text("9.99999"), "\"9.99999\""),
        (Value::Int(5), "5"),
        (Value::Float(1.0), "1"),
    ]
}

/// `getMoreThanTwenty()`.
fn more_than_twenty() -> Vec<(Value, &'static str)> {
    vec![
        (Value::Float(20.000_001), "20.000001"),
        (text("20.000001"), "\"20.000001\""),
        (Value::Int(21), "21"),
        (Value::Float(30.0), "30"),
    ]
}

/// `getTenthToTwentiethMarch2014()`.
fn tenth_to_twentieth_march_2014() -> Vec<Value> {
    ["March 10, 2014", "March 15, 2014", "March 20, 2014"]
        .iter()
        .map(|date| mutable(date))
        .chain(
            ["March 10, 2014", "March 15, 2014", "March 20, 2014"]
                .iter()
                .map(|date| immutable(date)),
        )
        .collect()
}

/// `getSoonerThanTenthMarch2014()`.
fn sooner_than_tenth_march_2014() -> Vec<(Value, String)> {
    vec![
        (mutable("March 20, 2013"), pretty("Mar 20, 2013")),
        (mutable("March 9, 2014"), pretty("Mar 9, 2014")),
        (immutable("March 20, 2013"), pretty("Mar 20, 2013")),
        (immutable("March 9, 2014"), pretty("Mar 9, 2014")),
    ]
}

/// `getLaterThanTwentiethMarch2014()`.
fn later_than_twentieth_march_2014() -> Vec<(Value, String)> {
    vec![
        (mutable("March 21, 2014"), pretty("Mar 21, 2014")),
        (mutable("March 9, 2015"), pretty("Mar 9, 2015")),
        (immutable("March 21, 2014"), pretty("Mar 21, 2014")),
        (immutable("March 9, 2015"), pretty("Mar 9, 2015")),
    ]
}

/// `new Limit($value)` (RangeValidatorTest.php).
fn limit(value: Value) -> Object {
    let class = ClassDef::of("Symfony\\Component\\Validator\\Tests\\Constraints\\Limit")
        .body("__construct", |this, args| {
            this.set("value", first(args));
            Ok(Value::Null)
        })
        .body("getValue", getter("value"));
    match class.new_object(&[value]) {
        Ok(object) => object,
        Err(error) => panic!("{error:?}"),
    }
}

/// `new MinMax($min, $max)` (RangeValidatorTest.php).
fn min_max(min: Value, max: Value) -> Object {
    let class = ClassDef::of("Symfony\\Component\\Validator\\Tests\\Constraints\\MinMax")
        .body("__construct", |this, args| {
            this.set("min", first(args));
            this.set("max", args.get(1).cloned().unwrap_or_default());
            Ok(Value::Null)
        })
        .body("getMin", getter("min"))
        .body("getMax", getter("max"));
    match class.new_object(&[min, max]) {
        Ok(object) => object,
        Err(error) => panic!("{error:?}"),
    }
}

/// `new MinMaxTyped()` with one property set.
fn min_max_typed(property: &str, value: i64) -> Object {
    let class =
        ClassDef::of("Symfony\\Component\\Validator\\Tests\\Constraints\\Fixtures\\MinMaxTyped");
    let object = match class.new_object(&[]) {
        Ok(object) => object,
        Err(error) => panic!("{error:?}"),
    };
    if let Some(store) = object.property_store() {
        store.set(property, Value::Int(value));
    }
    object
}

/// Validates each value with a fresh test and asserts no violation.
fn assert_valid(
    values: Vec<Value>,
    object: impl Fn() -> Option<Object>,
    options: &RangeOptions,
) -> TestResult {
    for value in values {
        let mut test = test_case();
        test.set_object(object(), None);
        test.validate(&value, &range(options.clone()))?;
        test.assert_no_violation();
    }
    Ok(())
}

/// The violation one invalid value raises.
struct Expected<'a> {
    message: &'a str,
    code: &'a str,
    parameters: Vec<(&'a str, Value)>,
}

fn assert_invalid(
    value: &Value,
    object: Option<Object>,
    options: RangeOptions,
    expected: Expected<'_>,
) -> TestResult {
    let mut test = test_case();
    test.set_object(object, None);
    test.validate(value, &range(options))?;
    let mut builder = test.build_violation(expected.message);
    for (key, parameter) in expected.parameters {
        builder = builder.set_parameter(key, parameter);
    }
    builder.set_code(expected.code).assert_raised();
    Ok(())
}

fn none() -> Option<Object> {
    None
}

#[test]
fn testNullIsValid() -> TestResult {
    let mut test = test_case();
    test.validate(
        &Value::Null,
        &range(RangeOptions {
            min: Value::Int(10),
            max: Value::Int(20),
            ..RangeOptions::default()
        }),
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testValidValuesMinNamed() -> TestResult {
    let options = RangeOptions {
        min: Value::Int(10),
        ..RangeOptions::default()
    };
    assert_valid(ten_to_twenty(), none, &options)
}

#[test]
fn testValidValuesMaxNamed() -> TestResult {
    let options = RangeOptions {
        max: Value::Int(20),
        ..RangeOptions::default()
    };
    assert_valid(ten_to_twenty(), none, &options)
}

#[test]
fn testValidValuesMinMaxNamed() -> TestResult {
    let options = RangeOptions {
        min: Value::Int(10),
        max: Value::Int(20),
        ..RangeOptions::default()
    };
    assert_valid(ten_to_twenty(), none, &options)
}

#[test]
fn testInvalidValuesMinNamed() -> TestResult {
    for (value, formatted) in less_than_ten() {
        assert_invalid(
            &value,
            None,
            RangeOptions {
                min: Value::Int(10),
                min_message: some("myMessage"),
                ..RangeOptions::default()
            },
            Expected {
                message: "myMessage",
                code: Range::TOO_LOW_ERROR,
                parameters: vec![
                    ("{{ value }}", text(formatted)),
                    ("{{ limit }}", Value::Int(10)),
                ],
            },
        )?;
    }
    Ok(())
}

#[test]
fn testInvalidValuesMaxNamed() -> TestResult {
    for (value, formatted) in more_than_twenty() {
        assert_invalid(
            &value,
            None,
            RangeOptions {
                max: Value::Int(20),
                max_message: some("myMessage"),
                ..RangeOptions::default()
            },
            Expected {
                message: "myMessage",
                code: Range::TOO_HIGH_ERROR,
                parameters: vec![
                    ("{{ value }}", text(formatted)),
                    ("{{ limit }}", Value::Int(20)),
                ],
            },
        )?;
    }
    Ok(())
}

fn not_in_range(formatted: Value, min: Value, max: Value) -> Expected<'static> {
    Expected {
        message: "myNotInRangeMessage",
        code: Range::NOT_IN_RANGE_ERROR,
        parameters: vec![
            ("{{ value }}", formatted),
            ("{{ min }}", min),
            ("{{ max }}", max),
        ],
    }
}

fn combined_options() -> RangeOptions {
    RangeOptions {
        min: Value::Int(10),
        max: Value::Int(20),
        not_in_range_message: some("myNotInRangeMessage"),
        ..RangeOptions::default()
    }
}

#[test]
fn testInvalidValuesCombinedMaxNamed() -> TestResult {
    for (value, formatted) in more_than_twenty() {
        assert_invalid(
            &value,
            None,
            combined_options(),
            not_in_range(text(formatted), Value::Int(10), Value::Int(20)),
        )?;
    }
    Ok(())
}

#[test]
fn testInvalidValuesCombinedMinNamed() -> TestResult {
    for (value, formatted) in less_than_ten() {
        assert_invalid(
            &value,
            None,
            combined_options(),
            not_in_range(text(formatted), Value::Int(10), Value::Int(20)),
        )?;
    }
    Ok(())
}

#[test]
fn testValidDatesMin() -> TestResult {
    let options = RangeOptions {
        min: text("March 10, 2014"),
        ..RangeOptions::default()
    };
    assert_valid(tenth_to_twentieth_march_2014(), none, &options)
}

#[test]
fn testValidDatesMax() -> TestResult {
    let options = RangeOptions {
        max: text("March 20, 2014"),
        ..RangeOptions::default()
    };
    assert_valid(tenth_to_twentieth_march_2014(), none, &options)
}

#[test]
fn testValidDatesMinMax() -> TestResult {
    let options = RangeOptions {
        min: text("March 10, 2014"),
        max: text("March 20, 2014"),
        ..RangeOptions::default()
    };
    assert_valid(tenth_to_twentieth_march_2014(), none, &options)
}

#[test]
fn testInvalidDatesMin() -> TestResult {
    for (value, formatted) in sooner_than_tenth_march_2014() {
        assert_invalid(
            &value,
            None,
            RangeOptions {
                min: text("March 10, 2014"),
                min_message: some("myMessage"),
                ..RangeOptions::default()
            },
            Expected {
                message: "myMessage",
                code: Range::TOO_LOW_ERROR,
                parameters: vec![
                    ("{{ value }}", text(&formatted)),
                    ("{{ limit }}", text(&pretty("Mar 10, 2014"))),
                ],
            },
        )?;
    }
    Ok(())
}

#[test]
fn testInvalidDatesMax() -> TestResult {
    for (value, formatted) in later_than_twentieth_march_2014() {
        assert_invalid(
            &value,
            None,
            RangeOptions {
                max: text("March 20, 2014"),
                max_message: some("myMessage"),
                ..RangeOptions::default()
            },
            Expected {
                message: "myMessage",
                code: Range::TOO_HIGH_ERROR,
                parameters: vec![
                    ("{{ value }}", text(&formatted)),
                    ("{{ limit }}", text(&pretty("Mar 20, 2014"))),
                ],
            },
        )?;
    }
    Ok(())
}

fn combined_dates() -> RangeOptions {
    RangeOptions {
        min: text("March 10, 2014"),
        max: text("March 20, 2014"),
        not_in_range_message: some("myNotInRangeMessage"),
        ..RangeOptions::default()
    }
}

fn march_limits() -> (Value, Value) {
    (text(&pretty("Mar 10, 2014")), text(&pretty("Mar 20, 2014")))
}

#[test]
fn testInvalidDatesCombinedMax() -> TestResult {
    for (value, formatted) in later_than_twentieth_march_2014() {
        let (min, max) = march_limits();
        assert_invalid(
            &value,
            None,
            combined_dates(),
            not_in_range(text(&formatted), min, max),
        )?;
    }
    Ok(())
}

#[test]
fn testInvalidDatesCombinedMin() -> TestResult {
    for (value, formatted) in sooner_than_tenth_march_2014() {
        let (min, max) = march_limits();
        assert_invalid(
            &value,
            None,
            combined_dates(),
            not_in_range(text(&formatted), min, max),
        )?;
    }
    Ok(())
}

fn assert_non_numeric(min: Value, max: Value, date_time_message: bool) -> TestResult {
    let constraint = range(RangeOptions {
        min,
        max,
        ..RangeOptions::default()
    });
    let mut test = test_case();
    test.validate(&text("abcd"), &constraint)?;
    let message = if date_time_message {
        &constraint.invalid_date_time_message
    } else {
        &constraint.invalid_message
    };
    test.build_violation(message.as_str())
        .set_parameter("{{ value }}", "\"abcd\"")
        .set_code(Range::INVALID_CHARACTERS_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testNonNumeric() -> TestResult {
    assert_non_numeric(Value::Int(10), Value::Int(20), false)
}

#[test]
fn testNonNumericWithParsableDatetimeMinAndMaxNull() -> TestResult {
    assert_non_numeric(text("March 10, 2014"), Value::Null, true)
}

#[test]
fn testNonNumericWithParsableDatetimeMaxAndMinNull() -> TestResult {
    assert_non_numeric(Value::Null, text("March 20, 2014"), true)
}

#[test]
fn testNonNumericWithParsableDatetimeMinAndMax() -> TestResult {
    assert_non_numeric(text("March 10, 2014"), text("March 20, 2014"), true)
}

#[test]
fn testNonNumericWithNonParsableDatetimeMin() -> TestResult {
    assert_non_numeric(text("March 40, 2014"), text("March 20, 2014"), false)
}

#[test]
fn testNonNumericWithNonParsableDatetimeMax() -> TestResult {
    assert_non_numeric(text("March 10, 2014"), text("March 50, 2014"), false)
}

#[test]
fn testNonNumericWithNonParsableDatetimeMinAndMax() -> TestResult {
    assert_non_numeric(text("March 40, 2014"), text("March 50, 2014"), false)
}

#[test]
fn testThrowsOnInvalidStringDates() {
    let message = |which: &str, given: &str, class: &str| {
        format!(
            "The {which} value \"{given}\" could not be converted to a \"{class}\" instance in the \"Symfony\\Component\\Validator\\Constraints\\Range\" constraint."
        )
    };
    let cases = [
        (
            message("min", "foo", "DateTimeImmutable"),
            immutable("now"),
            text("foo"),
            Value::Null,
        ),
        (
            message("min", "foo", "DateTime"),
            mutable("now"),
            text("foo"),
            Value::Null,
        ),
        (
            message("max", "foo", "DateTimeImmutable"),
            immutable("now"),
            Value::Null,
            text("foo"),
        ),
        (
            message("max", "foo", "DateTime"),
            mutable("now"),
            Value::Null,
            text("foo"),
        ),
        (
            message("min", "bar", "DateTimeImmutable"),
            immutable("now"),
            text("bar"),
            text("ccc"),
        ),
    ];
    for (expected, value, min, max) in cases {
        let mut test = test_case();
        let result = test.validate(
            &value,
            &range(RangeOptions {
                min,
                max,
                ..RangeOptions::default()
            }),
        );
        let Err(error) = result else {
            panic!("expected ConstraintDefinitionException");
        };
        assert!(matches!(error.class, Class::ConstraintDefinition));
        assert_eq!(error.message, expected);
    }
}

#[test]
fn testNoViolationOnNullObjectWithPropertyPaths() -> TestResult {
    let mut test = test_case();
    test.set_object(None, None);
    test.validate(
        &Value::Int(1),
        &range(RangeOptions {
            min_property_path: some("minPropertyPath"),
            max_property_path: some("maxPropertyPath"),
            ..RangeOptions::default()
        }),
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testValidValuesMinPropertyPathNamed() -> TestResult {
    let options = RangeOptions {
        min_property_path: some("value"),
        ..RangeOptions::default()
    };
    assert_valid(ten_to_twenty(), || Some(limit(Value::Int(10))), &options)
}

#[test]
fn testValidValuesMaxPropertyPath() -> TestResult {
    let options = RangeOptions {
        max_property_path: some("value"),
        ..RangeOptions::default()
    };
    assert_valid(ten_to_twenty(), || Some(limit(Value::Int(20))), &options)
}

#[test]
fn testValidValuesMaxPropertyPathNamed() -> TestResult {
    let options = RangeOptions {
        max_property_path: some("value"),
        ..RangeOptions::default()
    };
    assert_valid(ten_to_twenty(), || Some(limit(Value::Int(20))), &options)
}

fn min_max_paths() -> RangeOptions {
    RangeOptions {
        min_property_path: some("min"),
        max_property_path: some("max"),
        ..RangeOptions::default()
    }
}

#[test]
fn testValidValuesMinMaxPropertyPath() -> TestResult {
    assert_valid(
        ten_to_twenty(),
        || Some(min_max(Value::Int(10), Value::Int(20))),
        &min_max_paths(),
    )
}

#[test]
fn testInvalidValuesMinPropertyPath() -> TestResult {
    for (value, formatted) in less_than_ten() {
        assert_invalid(
            &value,
            Some(limit(Value::Int(10))),
            RangeOptions {
                min_property_path: some("value"),
                min_message: some("myMessage"),
                ..RangeOptions::default()
            },
            Expected {
                message: "myMessage",
                code: Range::TOO_LOW_ERROR,
                parameters: vec![
                    ("{{ value }}", text(formatted)),
                    ("{{ limit }}", Value::Int(10)),
                    ("{{ min_limit_path }}", text("value")),
                ],
            },
        )?;
    }
    Ok(())
}

#[test]
fn testInvalidValuesMaxPropertyPath() -> TestResult {
    for (value, formatted) in more_than_twenty() {
        assert_invalid(
            &value,
            Some(limit(Value::Int(20))),
            RangeOptions {
                max_property_path: some("value"),
                max_message: some("myMessage"),
                ..RangeOptions::default()
            },
            Expected {
                message: "myMessage",
                code: Range::TOO_HIGH_ERROR,
                parameters: vec![
                    ("{{ value }}", text(formatted)),
                    ("{{ limit }}", Value::Int(20)),
                    ("{{ max_limit_path }}", text("value")),
                ],
            },
        )?;
    }
    Ok(())
}

fn not_in_range_paths(formatted: Value, min: Value, max: Value) -> Expected<'static> {
    let mut expected = not_in_range(formatted, min, max);
    expected
        .parameters
        .push(("{{ max_limit_path }}", text("max")));
    expected
        .parameters
        .push(("{{ min_limit_path }}", text("min")));
    expected
}

fn min_max_paths_message() -> RangeOptions {
    RangeOptions {
        not_in_range_message: some("myNotInRangeMessage"),
        ..min_max_paths()
    }
}

#[test]
fn testInvalidValuesCombinedMaxPropertyPathNamed() -> TestResult {
    for (value, formatted) in more_than_twenty() {
        assert_invalid(
            &value,
            Some(min_max(Value::Int(10), Value::Int(20))),
            min_max_paths_message(),
            not_in_range_paths(text(formatted), Value::Int(10), Value::Int(20)),
        )?;
    }
    Ok(())
}

#[test]
fn testInvalidValuesCombinedMinPropertyPathNamed() -> TestResult {
    for (value, formatted) in less_than_ten() {
        assert_invalid(
            &value,
            Some(min_max(Value::Int(10), Value::Int(20))),
            min_max_paths_message(),
            not_in_range_paths(text(formatted), Value::Int(10), Value::Int(20)),
        )?;
    }
    Ok(())
}

#[test]
fn testViolationOnNullObjectWithDefinedMin() -> TestResult {
    for (value, formatted) in less_than_ten() {
        assert_invalid(
            &value,
            None,
            RangeOptions {
                min: Value::Int(10),
                max_property_path: some("max"),
                min_message: some("myMessage"),
                ..RangeOptions::default()
            },
            Expected {
                message: "myMessage",
                code: Range::TOO_LOW_ERROR,
                parameters: vec![
                    ("{{ value }}", text(formatted)),
                    ("{{ limit }}", Value::Int(10)),
                    ("{{ max_limit_path }}", text("max")),
                ],
            },
        )?;
    }
    Ok(())
}

#[test]
fn testViolationOnNullObjectWithDefinedMax() -> TestResult {
    for (value, formatted) in more_than_twenty() {
        assert_invalid(
            &value,
            None,
            RangeOptions {
                min_property_path: some("min"),
                max: Value::Int(20),
                max_message: some("myMessage"),
                ..RangeOptions::default()
            },
            Expected {
                message: "myMessage",
                code: Range::TOO_HIGH_ERROR,
                parameters: vec![
                    ("{{ value }}", text(formatted)),
                    ("{{ limit }}", Value::Int(20)),
                    ("{{ min_limit_path }}", text("min")),
                ],
            },
        )?;
    }
    Ok(())
}

#[test]
fn testValidDatesMinPropertyPath() -> TestResult {
    let options = RangeOptions {
        min_property_path: some("value"),
        ..RangeOptions::default()
    };
    assert_valid(
        tenth_to_twentieth_march_2014(),
        || Some(limit(text("March 10, 2014"))),
        &options,
    )
}

#[test]
fn testValidDatesMaxPropertyPath() -> TestResult {
    let options = RangeOptions {
        max_property_path: some("value"),
        ..RangeOptions::default()
    };
    assert_valid(
        tenth_to_twentieth_march_2014(),
        || Some(limit(text("March 20, 2014"))),
        &options,
    )
}

#[test]
fn testValidDatesMinMaxPropertyPath() -> TestResult {
    assert_valid(
        tenth_to_twentieth_march_2014(),
        || Some(min_max(text("March 10, 2014"), text("March 20, 2014"))),
        &min_max_paths(),
    )
}

#[test]
fn testInvalidDatesMinPropertyPath() -> TestResult {
    for (value, formatted) in sooner_than_tenth_march_2014() {
        assert_invalid(
            &value,
            Some(limit(text("March 10, 2014"))),
            RangeOptions {
                min_property_path: some("value"),
                min_message: some("myMessage"),
                ..RangeOptions::default()
            },
            Expected {
                message: "myMessage",
                code: Range::TOO_LOW_ERROR,
                parameters: vec![
                    ("{{ value }}", text(&formatted)),
                    ("{{ limit }}", text(&pretty("Mar 10, 2014"))),
                    ("{{ min_limit_path }}", text("value")),
                ],
            },
        )?;
    }
    Ok(())
}

#[test]
fn testInvalidDatesMaxPropertyPath() -> TestResult {
    for (value, formatted) in later_than_twentieth_march_2014() {
        assert_invalid(
            &value,
            Some(limit(text("March 20, 2014"))),
            RangeOptions {
                max_property_path: some("value"),
                max_message: some("myMessage"),
                ..RangeOptions::default()
            },
            Expected {
                message: "myMessage",
                code: Range::TOO_HIGH_ERROR,
                parameters: vec![
                    ("{{ value }}", text(&formatted)),
                    ("{{ limit }}", text(&pretty("Mar 20, 2014"))),
                    ("{{ max_limit_path }}", text("value")),
                ],
            },
        )?;
    }
    Ok(())
}

#[test]
fn testInvalidDatesCombinedMaxPropertyPath() -> TestResult {
    for (value, formatted) in later_than_twentieth_march_2014() {
        let (min, max) = march_limits();
        assert_invalid(
            &value,
            Some(min_max(text("March 10, 2014"), text("March 20, 2014"))),
            min_max_paths_message(),
            not_in_range_paths(text(&formatted), min, max),
        )?;
    }
    Ok(())
}

#[test]
fn testInvalidDatesCombinedMinPropertyPath() -> TestResult {
    for (value, formatted) in sooner_than_tenth_march_2014() {
        let (min, max) = march_limits();
        assert_invalid(
            &value,
            Some(min_max(text("March 10, 2014"), text("March 20, 2014"))),
            min_max_paths_message(),
            not_in_range_paths(text(&formatted), min, max),
        )?;
    }
    Ok(())
}

#[test]
fn testMinPropertyPathReferencingUninitializedProperty() -> TestResult {
    let mut test = test_case();
    test.set_object(Some(min_max_typed("max", 5)), None);
    test.validate(&Value::Int(5), &range(min_max_paths()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testMaxPropertyPathReferencingUninitializedProperty() -> TestResult {
    let mut test = test_case();
    test.set_object(Some(min_max_typed("min", 5)), None);
    test.validate(&Value::Int(5), &range(min_max_paths()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testMessageIfMinAndMaxSet() -> TestResult {
    let not_in_range_message = range(RangeOptions {
        min: text(""),
        ..RangeOptions::default()
    })
    .not_in_range_message;
    let cases = [
        (None, not_in_range_message),
        (
            some("not_in_range_message"),
            "not_in_range_message".to_owned(),
        ),
    ];
    for (message, expected) in cases {
        let mut test = test_case();
        test.validate(
            &Value::Int(12),
            &range(RangeOptions {
                min: Value::Int(1),
                max: Value::Int(10),
                not_in_range_message: message,
                ..RangeOptions::default()
            }),
        )?;
        let mut parameters = PhpArray::new();
        parameters.insert("{{ min }}", text("1"));
        parameters.insert("{{ max }}", text("10"));
        parameters.insert("{{ value }}", text("12"));
        test.build_violation(expected.as_str())
            .set_parameters(parameters)
            .set_code(Range::NOT_IN_RANGE_ERROR)
            .assert_raised();
    }
    Ok(())
}

fn mock_clock() -> MockClock {
    match MockClock::new("2025-01-15 00:00:00 UTC", None) {
        Ok(clock) => clock,
        Err(error) => panic!("{error:?}"),
    }
}

#[test]
fn testValidRelativeRangeWithMockClock() -> TestResult {
    let mut test = test_case();
    test.validator = Arc::new(RangeValidator::with_clock(Arc::new(mock_clock())));
    test.validate(
        &immutable("2025-01-10 00:00:00 UTC"),
        &range(RangeOptions {
            min: text("-10 days"),
            max: text("+10 days"),
            ..RangeOptions::default()
        }),
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testInvalidRelativeRangeWithMockClock() -> TestResult {
    let clock = mock_clock();
    let mut test = test_case();
    test.validator = Arc::new(RangeValidator::with_clock(Arc::new(clock.clone())));
    let value = immutable("2025-02-01 00:00:00 UTC");
    test.validate(
        &value,
        &range(RangeOptions {
            min: text("-10 days"),
            max: text("+10 days"),
            not_in_range_message: some("myMessage"),
            ..RangeOptions::default()
        }),
    )?;
    let now = clock.now().into_inner();
    let format = |date: &DateTimeImmutable| {
        php2rs_rustfony_validator::constraint_validator::pretty_date(date)
    };
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", text(&pretty("Feb 1, 2025")))
        .set_parameter("{{ min }}", text(&format(&now.modify("-10 days")?)))
        .set_parameter("{{ max }}", text(&format(&now.modify("+10 days")?)))
        .set_code(Range::NOT_IN_RANGE_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testAbsoluteRangeWithMockClock() -> TestResult {
    let mut test = test_case();
    test.validator = Arc::new(RangeValidator::with_clock(Arc::new(mock_clock())));
    test.validate(
        &immutable("2025-03-15 00:00:00 UTC"),
        &range(RangeOptions {
            min: text("2025-01-01"),
            max: text("2025-12-31"),
            ..RangeOptions::default()
        }),
    )?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testBackwardCompatWithoutClock() -> TestResult {
    let mut test = test_case();
    test.validate(
        &immutable("2025-03-15 00:00:00 UTC"),
        &range(RangeOptions {
            min: text("2025-01-01"),
            max: text("2025-12-31"),
            ..RangeOptions::default()
        }),
    )?;
    test.assert_no_violation();
    Ok(())
}

fn validate_limits(
    test: &mut ConstraintValidatorTestCase,
    value: &str,
    min: Value,
    max: Value,
) -> TestResult {
    test.validate(
        &text(value),
        &range(RangeOptions {
            min,
            max,
            ..RangeOptions::default()
        }),
    )?;
    Ok(())
}

#[test]
fn testIntegerStringsBeyondIntRangeOutsideRange() -> TestResult {
    let int_max = Value::Int(i64::MAX);
    let mut test = test_case();
    validate_limits(
        &mut test,
        "9223372036854775808",
        Value::Null,
        int_max.clone(),
    )?;
    validate_limits(
        &mut test,
        "\u{c}9223372036854775808",
        Value::Null,
        int_max.clone(),
    )?;
    validate_limits(
        &mut test,
        "10000000000000000000",
        Value::Null,
        text("9999999999999999999"),
    )?;
    validate_limits(
        &mut test,
        "-9223372036854775810",
        text("-9223372036854775809"),
        Value::Null,
    )?;

    test.build_violation("This value should be {{ limit }} or less.")
        .set_parameter("{{ value }}", "\"9223372036854775808\"")
        .set_parameter("{{ limit }}", int_max.clone())
        .set_code(Range::TOO_HIGH_ERROR)
        .build_next_violation("This value should be {{ limit }} or less.")
        .set_parameter("{{ value }}", "\"\u{c}9223372036854775808\"")
        .set_parameter("{{ limit }}", int_max)
        .set_code(Range::TOO_HIGH_ERROR)
        .build_next_violation("This value should be {{ limit }} or less.")
        .set_parameter("{{ value }}", "\"10000000000000000000\"")
        .set_parameter("{{ limit }}", "\"9999999999999999999\"")
        .set_code(Range::TOO_HIGH_ERROR)
        .build_next_violation("This value should be {{ limit }} or more.")
        .set_parameter("{{ value }}", "\"-9223372036854775810\"")
        .set_parameter("{{ limit }}", "\"-9223372036854775809\"")
        .set_code(Range::TOO_LOW_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testIntegerStringsBeyondIntRangeWithinRange() -> TestResult {
    let mut test = test_case();
    validate_limits(
        &mut test,
        "9999999999999999999",
        Value::Null,
        text("+10000000000000000000"),
    )?;
    validate_limits(
        &mut test,
        "9223372036854775808 ",
        Value::Int(i64::MAX),
        text("09223372036854775808"),
    )?;
    validate_limits(&mut test, "-0", Value::Int(0), text("+0"))?;
    validate_limits(&mut test, "2e1", Value::Int(10), Value::Int(20))?;

    test.assert_no_violation();
    Ok(())
}

/// `new Range(minPropertyPath: 'min', max: $max)`.
fn min_path(max: Value) -> RangeOptions {
    RangeOptions {
        min_property_path: some("min"),
        max,
        ..RangeOptions::default()
    }
}

/// `new Range(min: $min, maxPropertyPath: 'max')`.
fn max_path(min: Value) -> RangeOptions {
    RangeOptions {
        max_property_path: some("max"),
        min,
        ..RangeOptions::default()
    }
}

fn limits(min: Value, max: Value) -> RangeOptions {
    RangeOptions {
        min,
        max,
        ..RangeOptions::default()
    }
}

#[test]
fn testNan() -> TestResult {
    let nan = || Value::Float(f64::NAN);
    for options in [
        limits(Value::Int(10), Value::Int(20)),
        limits(Value::Int(10), Value::Null),
        limits(Value::Null, Value::Int(20)),
        min_path(Value::Int(20)),
        max_path(Value::Int(10)),
    ] {
        let message = range(options.clone()).invalid_message;
        assert_invalid(
            &nan(),
            Some(min_max(nan(), nan())),
            options,
            Expected {
                message: &message,
                code: Range::INVALID_CHARACTERS_ERROR,
                parameters: vec![("{{ value }}", text("NAN"))],
            },
        )?;
    }
    Ok(())
}

const MIN_MESSAGE: &str = "This value should be {{ limit }} or more.";
const MAX_MESSAGE: &str = "This value should be {{ limit }} or less.";
const NOT_IN_RANGE_MESSAGE: &str = "This value should be between {{ min }} and {{ max }}.";

/// The violation of `value` compared with one limit at a property path.
fn one_limit<'a>(value: &str, limit: &str, path: &str) -> Expected<'a> {
    let (message, code, key) = if path == "min" {
        (MIN_MESSAGE, Range::TOO_LOW_ERROR, "{{ min_limit_path }}")
    } else {
        (MAX_MESSAGE, Range::TOO_HIGH_ERROR, "{{ max_limit_path }}")
    };
    Expected {
        message,
        code,
        parameters: vec![
            ("{{ value }}", text(value)),
            ("{{ limit }}", text(limit)),
            (key, text(path)),
        ],
    }
}

/// The violation of 15 with two limits.
fn two_limits<'a>(value: &str, min: &str, max: &str, paths: &[&'a str]) -> Expected<'a> {
    let mut parameters = vec![
        ("{{ value }}", text(value)),
        ("{{ min }}", text(min)),
        ("{{ max }}", text(max)),
    ];
    for path in paths {
        let key = if *path == "min" {
            "{{ min_limit_path }}"
        } else {
            "{{ max_limit_path }}"
        };
        parameters.push((key, text(path)));
    }
    Expected {
        message: NOT_IN_RANGE_MESSAGE,
        code: Range::NOT_IN_RANGE_ERROR,
        parameters,
    }
}

#[test]
fn testInvalidStringDatesAtPropertyPath() -> TestResult {
    let value = pretty("Mar 15, 2014");
    for (options, path) in [
        (min_path(Value::Null), "min"),
        (max_path(Value::Null), "max"),
    ] {
        assert_invalid(
            &immutable("March 15, 2014"),
            Some(min_max(text("foo"), text("foo"))),
            options,
            one_limit(&value, "\"foo\"", path),
        )?;
    }
    Ok(())
}

/// 15 with limits that no number can be compared with: `limit` at the
/// property paths `min` and `max`.
fn assert_incomparable_limits(limit: &Value, string: &str) -> TestResult {
    let (ten, twenty) = (Value::Int(10), Value::Int(20));
    for (options, expected) in [
        (min_path(twenty), two_limits("15", string, "20", &["min"])),
        (max_path(ten), two_limits("15", "10", string, &["max"])),
        (min_path(Value::Null), one_limit("15", string, "min")),
        (max_path(Value::Null), one_limit("15", string, "max")),
    ] {
        assert_invalid(
            &Value::Int(15),
            Some(min_max(limit.clone(), limit.clone())),
            options,
            expected,
        )?;
    }
    Ok(())
}

#[test]
fn testNanLimitFromPropertyPath() -> TestResult {
    assert_incomparable_limits(&Value::Float(f64::NAN), "NAN")
}

#[test]
fn testNonNumericLimit() -> TestResult {
    assert_invalid(
        &Value::Int(15),
        None,
        limits(Value::Int(10), text("abc")),
        two_limits("15", "10", "\"abc\"", &[]),
    )?;
    let mut expected = one_limit("15", "\"abc\"", "max");
    expected.parameters.pop();
    assert_invalid(
        &Value::Int(15),
        None,
        limits(Value::Null, text("abc")),
        expected,
    )?;
    assert_incomparable_limits(&text("abc"), "\"abc\"")
}

#[test]
fn testDateLimitsWithNumericValue() -> TestResult {
    assert_invalid(
        &Value::Int(1),
        Some(min_max(
            immutable("March 10, 2014"),
            immutable("March 20, 2014"),
        )),
        min_max_paths(),
        two_limits(
            "1",
            &pretty("Mar 10, 2014"),
            &pretty("Mar 20, 2014"),
            &["max", "min"],
        ),
    )
}

#[test]
fn testNumericLimitsWithDateValue() -> TestResult {
    assert_invalid(
        &immutable("March 15, 2014"),
        None,
        limits(Value::Int(10), Value::Int(20)),
        two_limits(&pretty("Mar 15, 2014"), "10", "20", &[]),
    )
}

/// `new \BcMath\Number($text)`.
fn number(text: &str) -> Value {
    BcNumber::parse(text.as_bytes()).map_or(Value::Null, Value::new_object)
}

fn assert_number_in_range(value: &str, min: Value, max: Value) -> TestResult {
    assert_valid(vec![number(value)], none, &limits(min, max))
}

fn assert_number_too_low(value: &str, min: Value, limit: &str) -> TestResult {
    assert_invalid(
        &number(value),
        None,
        RangeOptions {
            min,
            min_message: some("myMessage"),
            ..RangeOptions::default()
        },
        Expected {
            message: "myMessage",
            code: Range::TOO_LOW_ERROR,
            parameters: vec![("{{ value }}", text(value)), ("{{ limit }}", text(limit))],
        },
    )
}

fn assert_number_too_high(value: &str, max: Value, limit: &str) -> TestResult {
    assert_invalid(
        &number(value),
        None,
        RangeOptions {
            max,
            max_message: some("myMessage"),
            ..RangeOptions::default()
        },
        Expected {
            message: "myMessage",
            code: Range::TOO_HIGH_ERROR,
            parameters: vec![("{{ value }}", text(value)), ("{{ limit }}", text(limit))],
        },
    )
}

fn assert_number_not_in_range(value: &str, min: Value, max: Value) -> TestResult {
    assert_invalid(
        &number(value),
        None,
        RangeOptions {
            min,
            max,
            not_in_range_message: some("myMessage"),
            ..RangeOptions::default()
        },
        Expected {
            message: "myMessage",
            code: Range::NOT_IN_RANGE_ERROR,
            parameters: vec![
                ("{{ value }}", text(value)),
                ("{{ min }}", text("10")),
                ("{{ max }}", text("20")),
            ],
        },
    )
}

#[test]
fn testValidBcMathNumberWithScalarLimits() -> TestResult {
    assert_number_in_range("10.5", Value::Int(10), Value::Int(20))
}

#[test]
fn testValidBcMathNumberWithStringLimits() -> TestResult {
    assert_number_in_range("10.5", text("10"), text("20"))
}

#[test]
fn testValidBcMathNumberWithBcMathLimits() -> TestResult {
    assert_number_in_range("10.5", number("10"), number("20"))
}

#[test]
fn testBcMathNumberTooLow() -> TestResult {
    assert_number_too_low("9.5", Value::Int(10), "10")
}

#[test]
fn testBcMathNumberTooHigh() -> TestResult {
    assert_number_too_high("20.5", Value::Int(20), "20")
}

#[test]
fn testBcMathNumberNotInRange() -> TestResult {
    assert_number_not_in_range("20.5", Value::Int(10), Value::Int(20))
}

#[test]
fn testBcMathNumberComparesWithFullPrecision() -> TestResult {
    assert_number_too_high("10.0000000001", Value::Int(10), "10")
}

/// PHP truncates the float to an integer when comparing it with a
/// `BcMath\Number`, which would make 10.2 greater than 10.5.
#[test]
fn testBcMathNumberWithFloatLimitTooLow() -> TestResult {
    assert_number_too_low("10.2", Value::Float(10.5), "10.5")
}

#[test]
fn testValidBcMathNumberWithFloatLimits() -> TestResult {
    assert_number_in_range("10.2", Value::Float(9.5), Value::Float(10.5))
}

#[test]
fn testBcMathNumberWithInfiniteLimitDoesNotThrow() -> TestResult {
    // INF/NAN cannot be represented as a BcMath\Number; the limit is left
    // untouched and the native comparison applies, without raising an error.
    assert_number_in_range(
        "10.2",
        Value::Float(f64::NEG_INFINITY),
        Value::Float(f64::INFINITY),
    )
}

#[test]
fn testBcMathNumberWithNonNumericLimit() -> TestResult {
    assert_number_too_high("10.2", text("abc"), "\"abc\"")
}

#[test]
fn testBcMathNumberWithSmallFloatLimitTooLow() -> TestResult {
    assert_number_too_low("0.00000005", Value::Float(0.000_000_1), "0.0000001")
}

#[test]
fn testBcMathNumberWithLargeFloatLimitTooHigh() -> TestResult {
    assert_number_too_high(
        "100000000000000000001",
        Value::Float(1.0E+20),
        "100000000000000000000",
    )
}

#[test]
fn testBcMathNumberWithExponentNotationStringLimitTooLow() -> TestResult {
    assert_number_too_low("0.00000005", text("1.0E-7"), "0.0000001")
}

#[test]
fn testBcMathNumberLimits() -> TestResult {
    assert_valid(
        vec![Value::Int(15)],
        none,
        &limits(number("10"), number("20")),
    )
}
