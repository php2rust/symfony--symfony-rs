//! DateTimeNormalizerTest.php at symfony/serializer.
//!
//! `DateTimeChild` and `DateTimeImmutableChild` (the test file's
//! subclasses of the date classes) are declared in the class table. The
//! deprecations are read with `symfony_deprecation_contracts::collect`.
//!
//! Upstream: symfony/serializer Tests/Normalizer/DateTimeNormalizerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::object::{DateTime, date_of};
use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone, FormatError};
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_serializer::encoder::csv_encoder::{AS_COLLECTION_KEY, CsvEncoder};
use php2rs_rustfony_serializer::encoder::xml_encoder::XmlEncoder;
use php2rs_rustfony_serializer::exception::Class;
use php2rs_rustfony_serializer::normalizer::date_time_normalizer::{
    CAST_KEY, FORCE_TIMEZONE_KEY, FORMAT_KEY, TIMEZONE_KEY,
};
use php2rs_rustfony_serializer::normalizer::{
    DateTimeNormalizer, DenormalizerInterface, NormalizerInterface,
};
use php2rs_rustfony_serializer::php::date_child::DateChild;
use php2rs_rustfony_serializer::{Serializer, SerializerInterface};
use rstest::rstest;
use symfony_deprecation_contracts::{Deprecation, collect};
use symfony_type_info::class_table;

fn zone(name: &str) -> DateTimeZone {
    DateTimeZone::new(name).unwrap()
}

fn zone_value(name: &str) -> Value {
    Value::new_object(zone(name))
}

/// `new \DateTimeImmutable($datetime, $timezone)`.
fn immutable(datetime: &str, timezone: Option<&str>) -> DateTimeImmutable {
    DateTimeImmutable::new(datetime, timezone.map(zone).as_ref()).unwrap()
}

fn immutable_value(datetime: &str, timezone: Option<&str>) -> Value {
    Value::new_object(immutable(datetime, timezone))
}

/// `new \DateTime($datetime, $timezone)`.
fn mutable_value(datetime: &str, timezone: Option<&str>) -> Value {
    DateTime::object(immutable(datetime, timezone))
}

/// `$type::createFromFormat($format, $datetime, $timezone)`.
fn from_format(format: &str, datetime: &str, timezone: Option<&str>) -> DateTimeImmutable {
    match DateTimeImmutable::create_from_format(format, datetime, timezone.map(zone).as_ref()) {
        Ok(date) => date,
        Err(FormatError::Failed(_) | FormatError::Date(_)) => panic!("{format}: {datetime}"),
    }
}

fn normalize(normalizer: &DateTimeNormalizer, data: &Value, context: &PhpArray) -> Value {
    normalizer.normalize(data, None, context).unwrap()
}

fn denormalize(
    normalizer: &DateTimeNormalizer,
    data: Value,
    ty: &str,
    context: &PhpArray,
) -> php2rs_rustfony_serializer::Result<DateTimeImmutable> {
    normalizer
        .denormalize(data, ty, None, context)
        .map(|value| date_of(&value).unwrap())
}

fn is_unexpected_value(error: &php2rs_rustfony_serializer::Error) -> bool {
    error.is_a("Symfony\\Component\\Serializer\\Exception\\UnexpectedValueException")
}

#[test]
fn testSupportsNormalization() {
    let normalizer = DateTimeNormalizer::default();
    let supports = |data: &Value| {
        normalizer
            .supports_normalization(data, None, &PhpArray::new())
            .unwrap()
    };
    assert!(supports(&DateTime::object(DateTimeImmutable::now())));
    assert!(supports(&Value::new_object(DateTimeImmutable::now())));
    assert!(!supports(&StdClass::object(PhpArray::new())));
}

#[test]
fn testNormalize() {
    let normalizer = DateTimeNormalizer::default();
    let empty = PhpArray::new();
    assert_eq!(
        normalize(
            &normalizer,
            &mutable_value("2016/01/01", Some("UTC")),
            &empty
        ),
        Value::from("2016-01-01T00:00:00+00:00")
    );
    assert_eq!(
        normalize(
            &normalizer,
            &immutable_value("2016/01/01", Some("UTC")),
            &empty
        ),
        Value::from("2016-01-01T00:00:00+00:00")
    );
}

#[test]
fn testNormalizeUsingFormatPassedInContext() {
    assert_eq!(
        normalize(
            &DateTimeNormalizer::default(),
            &immutable_value("2016/01/01", None),
            &php_array![FORMAT_KEY => "Y"]
        ),
        Value::from("2016")
    );
}

#[test]
fn testNormalizeUsingFormatPassedInConstructor() {
    let normalizer = DateTimeNormalizer::new(&php_array![FORMAT_KEY => "y"]);
    assert_eq!(
        normalize(
            &normalizer,
            &immutable_value("2016/01/01", Some("UTC")),
            &PhpArray::new()
        ),
        Value::from("16")
    );
}

#[test]
fn testNormalizeUsingTimeZonePassedInConstructor() {
    let normalizer = DateTimeNormalizer::new(&php_array![TIMEZONE_KEY => zone_value("Asia/Tokyo")]);

    assert_eq!(
        normalize(
            &normalizer,
            &immutable_value("2016/12/01", Some("Asia/Tokyo")),
            &PhpArray::new()
        ),
        Value::from("2016-12-01T00:00:00+09:00")
    );
    assert_eq!(
        normalize(
            &normalizer,
            &immutable_value("2016/12/01", Some("UTC")),
            &PhpArray::new()
        ),
        Value::from("2016-12-01T09:00:00+09:00")
    );
}

#[test]
fn testNormalizeUsingTimeZonePassedInContext() {
    // normalizeUsingTimeZonePassedInContextProvider()
    let cases = [
        (
            "2016-12-01T00:00:00+00:00",
            immutable_value("2016/12/01", Some("UTC")),
            Value::Null,
        ),
        (
            "2016-12-01T00:00:00+09:00",
            immutable_value("2016/12/01", Some("Asia/Tokyo")),
            zone_value("Asia/Tokyo"),
        ),
        (
            "2016-12-01T09:00:00+09:00",
            immutable_value("2016/12/01", Some("UTC")),
            zone_value("Asia/Tokyo"),
        ),
        (
            "2016-12-01T09:00:00+09:00",
            mutable_value("2016/12/01", Some("UTC")),
            zone_value("Asia/Tokyo"),
        ),
    ];
    let normalizer = DateTimeNormalizer::default();
    for (expected, input, timezone) in cases {
        assert_eq!(
            normalize(&normalizer, &input, &php_array![TIMEZONE_KEY => timezone]),
            Value::from(expected)
        );
    }
}

#[test]
fn testNormalizeUsingTimeZonePassedInContextAndFormattedWithMicroseconds() {
    let input = || from_format("Y-m-d\\TH:i:s.u", "2018-12-01T18:03:06.067634", Some("UTC"));
    let kyiv = if DateTimeZone::new("Europe/Kyiv").is_ok() {
        "Europe/Kyiv"
    } else {
        "Europe/Kiev"
    };
    // normalizeUsingTimeZonePassedInContextAndExpectedFormatWithMicrosecondsProvider()
    let cases = [
        (
            "2018-12-01T18:03:06.067634",
            "Y-m-d\\TH:i:s.u",
            DateTime::object(input()),
            Value::Null,
        ),
        (
            "2018-12-01T18:03:06.067634",
            "Y-m-d\\TH:i:s.u",
            DateTime::object(input()),
            zone_value("UTC"),
        ),
        (
            "2018-12-01T19:03:06.067634+01:00",
            "Y-m-d\\TH:i:s.uP",
            Value::new_object(input()),
            zone_value("Europe/Rome"),
        ),
        (
            "2018-12-01T20:03:06.067634+02:00",
            "Y-m-d\\TH:i:s.uP",
            DateTime::object(input()),
            zone_value(kyiv),
        ),
        (
            "2018-12-01T19:03:06.067634",
            "Y-m-d\\TH:i:s.u",
            DateTime::object(input()),
            zone_value("Europe/Berlin"),
        ),
    ];
    let normalizer = DateTimeNormalizer::default();
    for (expected, format, input, timezone) in cases {
        assert_eq!(
            normalize(
                &normalizer,
                &input,
                &php_array![TIMEZONE_KEY => timezone, FORMAT_KEY => format]
            ),
            Value::from(expected)
        );
    }
}

/// `provideNormalizeUsingCastCases()`: value, format, cast, expected.
fn normalize_using_cast_cases() -> Vec<(Value, &'static str, Value, Value)> {
    let date =
        |format: &str, datetime: &str| Value::new_object(from_format(format, datetime, None));
    vec![
        (
            date("U", "1703071202"),
            "Y",
            Value::Null,
            Value::from("2023"),
        ),
        (
            date("U", "1703071202"),
            "Y",
            Value::from("int"),
            Value::Int(2023),
        ),
        (
            date("U", "1703071202"),
            "Ymd",
            Value::from("int"),
            Value::Int(20_231_220),
        ),
        (
            date("U", "1703071202"),
            "Y",
            Value::from("int"),
            Value::Int(2023),
        ),
        (
            date("U.v", "1703071202.388"),
            "U.v",
            Value::from("float"),
            Value::Float(1_703_071_202.388),
        ),
        (
            date("U.u", "1703071202.388811"),
            "U.u",
            Value::from("float"),
            Value::Float(1_703_071_202.388_811),
        ),
        (
            immutable_value("@-0.123456", None),
            "U.u",
            Value::from("float"),
            Value::Float(-0.123_456),
        ),
        (
            immutable_value("@-0.250", None),
            "U.v",
            Value::from("float"),
            Value::Float(-0.25),
        ),
    ]
}

#[test]
fn testNormalizeUsingCastPassedInConstructor() {
    for (value, format, cast, expected) in normalize_using_cast_cases() {
        let normalizer = DateTimeNormalizer::new(&php_array![CAST_KEY => cast]);
        assert_eq!(
            normalize(&normalizer, &value, &php_array![FORMAT_KEY => format]),
            expected
        );
    }
}

#[test]
fn testNormalizeUsingCastPassedInContext() {
    let normalizer = DateTimeNormalizer::default();
    for (value, format, cast, expected) in normalize_using_cast_cases() {
        assert_eq!(
            normalize(
                &normalizer,
                &value,
                &php_array![FORMAT_KEY => format, CAST_KEY => cast]
            ),
            expected
        );
    }
}

#[test]
fn testNormalizeInvalidObjectThrowsException() {
    let error = DateTimeNormalizer::default()
        .normalize(&StdClass::object(PhpArray::new()), None, &PhpArray::new())
        .unwrap_err();
    assert_eq!(error.class, Class::InvalidArgument);
    assert_eq!(
        error.get_message(),
        "The object must implement the \"\\DateTimeInterface\"."
    );
}

#[test]
fn testDenormalizeWithNullDefaultFormat() {
    let normalizer = DateTimeNormalizer::new(&php_array![FORMAT_KEY => Value::Null]);
    assert_eq!(
        denormalize(
            &normalizer,
            Value::from("2016-01-01T00:00:00+00:00"),
            "DateTimeImmutable",
            &PhpArray::new()
        )
        .unwrap(),
        immutable("2016-01-01T00:00:00+00:00", None)
    );
}

#[test]
fn testDenormalizeWithExplicitNullFormatSuppressesDeprecation() {
    assert_eq!(
        denormalize(
            &DateTimeNormalizer::default(),
            Value::from("  2016-01-01T00:00:00+00:00  "),
            "DateTime",
            &php_array![FORMAT_KEY => Value::Null]
        )
        .unwrap(),
        immutable("2016/01/01", Some("UTC"))
    );
}

#[test]
fn testDenormalizeUsingTimezonePassedInConstructor() {
    let normalizer = DateTimeNormalizer::new(&php_array![TIMEZONE_KEY => zone_value("Asia/Tokyo")]);
    assert_eq!(
        denormalize(
            &normalizer,
            Value::from("2016.12.01 17:35:00"),
            "DateTimeImmutable",
            &php_array![FORMAT_KEY => "Y.m.d H:i:s"]
        )
        .unwrap(),
        immutable("2016/12/01 17:35:00", Some("Asia/Tokyo"))
    );
}

#[test]
fn testDenormalizeUsingFormatPassedInContext() {
    let normalizer = DateTimeNormalizer::default();
    for ty in ["DateTimeInterface", "DateTimeImmutable", "DateTime"] {
        assert_eq!(
            denormalize(
                &normalizer,
                Value::from("2016.01.01"),
                ty,
                &php_array![FORMAT_KEY => "Y.m.d|"]
            )
            .unwrap(),
            immutable("2016/01/01", None)
        );
    }
}

#[test]
fn testDenormalizeUsingTimezonePassedInContext() {
    // denormalizeUsingTimezonePassedInContextProvider()
    let cases = [
        // with timezone
        (
            "2016/12/01 17:35:00",
            immutable("2016/12/01 17:35:00", Some("Asia/Tokyo")),
            zone_value("Asia/Tokyo"),
            "Y/m/d H:i:s",
        ),
        // with timezone as string
        (
            "2016/12/01 17:35:00",
            immutable("2016/12/01 17:35:00", Some("Asia/Tokyo")),
            Value::from("Asia/Tokyo"),
            "Y/m/d H:i:s",
        ),
        // with format without timezone information
        (
            "2016.12.01 17:35:00",
            immutable("2016/12/01 17:35:00", Some("Asia/Tokyo")),
            zone_value("Asia/Tokyo"),
            "Y.m.d H:i:s",
        ),
        // ignored with format with timezone information
        (
            "2016-12-01T17:35:00Z",
            immutable("2016/12/01 17:35:00", Some("UTC")),
            Value::from("Europe/Paris"),
            "Y-m-d\\TH:i:sP",
        ),
    ];
    let normalizer = DateTimeNormalizer::default();
    for (input, expected, timezone, format) in cases {
        assert_eq!(
            denormalize(
                &normalizer,
                Value::from(input),
                "DateTimeInterface",
                &php_array![TIMEZONE_KEY => timezone, FORMAT_KEY => format]
            )
            .unwrap(),
            expected
        );
    }
}

/// The zone of a denormalized date: `$actual->getTimezone()`.
fn denormalized_zone(normalizer: &DateTimeNormalizer, context: &PhpArray) -> DateTimeZone {
    denormalize(
        normalizer,
        Value::from("2016-12-01T12:34:56+0000"),
        "DateTimeInterface",
        context,
    )
    .unwrap()
    .get_timezone()
}

#[test]
fn testDenormalizeUsingPreserveContextTimezoneAndFormatPassedInConstructor() {
    let normalizer = DateTimeNormalizer::new(&php_array![
        TIMEZONE_KEY => zone_value("Asia/Tokyo"),
        FORMAT_KEY => "Y-m-d\\TH:i:sO",
        FORCE_TIMEZONE_KEY => true,
    ]);
    assert_eq!(
        denormalized_zone(&normalizer, &PhpArray::new()),
        zone("Asia/Tokyo")
    );
}

#[test]
fn testDenormalizeUsingPreserveContextTimezoneAndFormatPassedInContext() {
    assert_eq!(
        denormalized_zone(
            &DateTimeNormalizer::default(),
            &php_array![
                TIMEZONE_KEY => zone_value("Asia/Tokyo"),
                FORMAT_KEY => "Y-m-d\\TH:i:sO",
                FORCE_TIMEZONE_KEY => true,
            ]
        ),
        zone("Asia/Tokyo")
    );
}

#[test]
fn testDenormalizeUsingPreserveContextTimezoneWithoutFormat() {
    assert_eq!(
        denormalized_zone(
            &DateTimeNormalizer::default(),
            &php_array![
                TIMEZONE_KEY => zone_value("Asia/Tokyo"),
                FORCE_TIMEZONE_KEY => true,
            ]
        ),
        zone("Asia/Tokyo")
    );
}

#[test]
fn testDenormalizeUsingPreserveContextShouldBeIgnoredWithoutTimezoneInContext() {
    assert_eq!(
        denormalized_zone(
            &DateTimeNormalizer::default(),
            &php_array![FORCE_TIMEZONE_KEY => true]
        ),
        zone("+00:00")
    );
}

#[test]
fn testDenormalizeInvalidDataThrowsException() {
    let error = denormalize(
        &DateTimeNormalizer::default(),
        Value::from("invalid date"),
        "DateTimeInterface",
        &PhpArray::new(),
    )
    .unwrap_err();
    assert!(is_unexpected_value(&error));
}

const NOT_A_STRING: &str = "The data is either not an string, an empty string, or null; you should pass a string that can be parsed with the passed format or a valid DateTime string.";

#[test]
fn testDenormalizeWrongTypeThrowsException() {
    let error = denormalize(
        &DateTimeNormalizer::default(),
        Value::Array(php_array![
            "date" => "2023-03-03 00:00:00.000000",
            "timezone_type" => 1,
            "timezone" => "+01:00",
        ]),
        "DateTimeInterface",
        &PhpArray::new(),
    )
    .unwrap_err();
    assert!(is_unexpected_value(&error));
    assert_eq!(error.get_message(), NOT_A_STRING);
}

#[test]
fn testDenormalizeNullThrowsException() {
    let error = denormalize(
        &DateTimeNormalizer::default(),
        Value::Null,
        "DateTimeInterface",
        &PhpArray::new(),
    )
    .unwrap_err();
    assert!(is_unexpected_value(&error));
    assert_eq!(error.get_message(), NOT_A_STRING);
}

#[test]
fn testDenormalizeEmptyStringThrowsException() {
    let error = denormalize(
        &DateTimeNormalizer::default(),
        Value::from(""),
        "DateTimeInterface",
        &PhpArray::new(),
    )
    .unwrap_err();
    assert!(is_unexpected_value(&error));
    assert_eq!(error.get_message(), NOT_A_STRING);
}

#[test]
fn testDenormalizeStringWithSpacesOnlyThrowsAnException() {
    let error = denormalize(
        &DateTimeNormalizer::default(),
        Value::from("  "),
        "DateTimeInterface",
        &PhpArray::new(),
    )
    .unwrap_err();
    assert!(is_unexpected_value(&error));
    assert_eq!(error.get_message(), NOT_A_STRING);
}

#[test]
fn testDenormalizeDateTimeStringWithSpacesUsingFormatPassedInContextThrowsAnException() {
    let error = denormalize(
        &DateTimeNormalizer::default(),
        Value::from("  2016.01.01  "),
        "DateTime",
        &php_array![FORMAT_KEY => "Y.m.d|"],
    )
    .unwrap_err();
    assert!(is_unexpected_value(&error));
    assert!(error.get_message().contains(
        "Parsing datetime string \"  2016.01.01  \" using format \"Y.m.d|\" resulted in 2 errors: \nat position 0: Unexpected data found.\nat position 12: Trailing data"
    ));
}

#[test]
fn testDenormalizeTimestampWithFormatInContext() {
    let date = denormalize(
        &DateTimeNormalizer::default(),
        Value::Int(1_698_202_249),
        "DateTimeInterface",
        &php_array![FORMAT_KEY => "U"],
    )
    .unwrap();
    assert_eq!(date.format("Y-m-d H:i:s"), "2023-10-25 02:50:49");
}

#[test]
fn testDenormalizeTimestampWithFormatInDefaultContext() {
    let normalizer = DateTimeNormalizer::new(&php_array![FORMAT_KEY => "U"]);
    let date = denormalize(
        &normalizer,
        Value::Int(1_698_202_249),
        "DateTimeInterface",
        &PhpArray::new(),
    )
    .unwrap();
    assert_eq!(date.format("Y-m-d H:i:s"), "2023-10-25 02:50:49");
}

#[test]
fn testDenormalizeDateTimeStringWithDefaultContextFormat() {
    let format = "d/m/Y";
    let normalizer = DateTimeNormalizer::new(&php_array![FORMAT_KEY => format]);
    let date = denormalize(
        &normalizer,
        Value::from("01/10/2018"),
        "DateTimeInterface",
        &PhpArray::new(),
    )
    .unwrap();
    assert_eq!(date.format(format), "01/10/2018");
}

#[test]
fn testDenormalizeFormatMismatchThrowsException() {
    let error = denormalize(
        &DateTimeNormalizer::default(),
        Value::from("2016-01-01T00:00:00+00:00"),
        "DateTimeInterface",
        &php_array![FORMAT_KEY => "Y-m-d|"],
    )
    .unwrap_err();
    assert!(is_unexpected_value(&error));
}

#[test]
fn testDenormalizeNullByteThrowsException() {
    let error = denormalize(
        &DateTimeNormalizer::default(),
        Value::from("2016-01-01T00:00:00+00:00\0"),
        "DateTimeInterface",
        &PhpArray::new(),
    )
    .unwrap_err();
    assert!(matches!(error.class, Class::NotNormalizableValue(_)));
}

#[test]
fn testDenormalizeNullByteUsingFormatPassedInContextThrowsException() {
    let error = denormalize(
        &DateTimeNormalizer::default(),
        Value::from("2016-01-01\0"),
        "DateTimeInterface",
        &php_array![FORMAT_KEY => "Y-m-d"],
    )
    .unwrap_err();
    assert!(matches!(error.class, Class::NotNormalizableValue(_)));
}

/// The message of the loose-parsing deprecation for `data`, `ty` and
/// `format`.
fn loose_deprecation(data: &str, ty: &str, format: &str) -> String {
    format!(
        "Since symfony/serializer 8.1: Parsing date \"{data}\" for type \"{ty}\" using the loose constructor is deprecated and will throw a \"Symfony\\Component\\Serializer\\Exception\\NotNormalizableValueException\" in 9.0 when it does not match the default format \"{format}\". Either fix the input to match the format, or pass \"datetime_format\" => null in the denormalization context to opt in to the loose parser explicitly."
    )
}

fn messages(deprecations: &[Deprecation]) -> Vec<String> {
    deprecations
        .iter()
        .map(|d| String::from_utf8_lossy(&d.message).into_owned())
        .collect()
}

#[test]
fn testDenormalizeAndShowDeprecationForDateTime() {
    let (result, deprecations) = collect(|| {
        denormalize(
            &DateTimeNormalizer::default(),
            Value::from("  2016-01-01T00:00:00+00:00  "),
            "DateTime",
            &PhpArray::new(),
        )
    });
    assert_eq!(
        vec![loose_deprecation(
            "  2016-01-01T00:00:00+00:00  ",
            "DateTime",
            "Y-m-d\\TH:i:sP"
        )],
        messages(&deprecations)
    );
    assert_eq!(immutable("2016/01/01", Some("UTC")), result.unwrap());
}

#[test]
fn testDenormalizeDateTimeStringWithDefaultContextAllowsErrorFormat() {
    let format = "d/m/Y"; // the default format
    let string = "2020-01-01"; // the value which is in the wrong format, but is accepted because of `new \DateTimeImmutable` in DateTimeNormalizer::denormalize

    let normalizer = DateTimeNormalizer::new(&php_array![FORMAT_KEY => format]);
    let (denormalized_date, deprecations) = collect(|| {
        denormalize(
            &normalizer,
            Value::from(string),
            "DateTimeInterface",
            &PhpArray::new(),
        )
    });
    assert_eq!(
        vec![loose_deprecation(string, "DateTimeImmutable", format)],
        messages(&deprecations)
    );
    assert_eq!("2020-01-01", denormalized_date.unwrap().format("Y-m-d"));
}

/// `Symfony\Component\Serializer\Tests\Normalizer\DateTimeChild`.
const DATE_TIME_CHILD: &str = "Symfony\\Component\\Serializer\\Tests\\Normalizer\\DateTimeChild";

/// `Symfony\Component\Serializer\Tests\Normalizer\DateTimeImmutableChild`.
const DATE_TIME_IMMUTABLE_CHILD: &str =
    "Symfony\\Component\\Serializer\\Tests\\Normalizer\\DateTimeImmutableChild";

/// `ThrowingDateTimeImmutable`, whose `createFromFormat()` throws when the
/// format does not match. The port does not call the method of a subclass:
/// both give the same answer in `denormalize()`.
const THROWING_DATE_TIME_IMMUTABLE: &str =
    "Symfony\\Component\\Serializer\\Tests\\Normalizer\\ThrowingDateTimeImmutable";

/// `ReparsingDateTimeImmutable`, whose constructor parses a second date.
/// The port does not run the constructor of a subclass: its answer comes
/// from `date_parse()` of the data.
const REPARSING_DATE_TIME_IMMUTABLE: &str =
    "Symfony\\Component\\Serializer\\Tests\\Normalizer\\ReparsingDateTimeImmutable";

/// The test file's `class DateTimeChild extends \DateTime {}` and
/// `class DateTimeImmutableChild extends \DateTimeImmutable {}`.
fn declare_children() {
    class_table::declare_class(ClassInfo::new(DATE_TIME_CHILD).extends_name("DateTime"));
    class_table::declare_class(
        ClassInfo::new(DATE_TIME_IMMUTABLE_CHILD).extends_name("DateTimeImmutable"),
    );
    class_table::declare_class(
        ClassInfo::new(THROWING_DATE_TIME_IMMUTABLE).extends_name("DateTimeImmutable"),
    );
    class_table::declare_class(
        ClassInfo::new(REPARSING_DATE_TIME_IMMUTABLE).extends_name("DateTimeImmutable"),
    );
}

/// `assertEquals($expected, $actual)` of two date objects (PHPUnit's
/// `DateTimeComparator`: the same instant), and the same class.
fn assert_equals(expected: &Value, actual: &Value) {
    let instant = |value: &Value| {
        let date = DateChild::date_of(value).unwrap();
        (date.get_timestamp(), date.get_microsecond())
    };
    let class = |value: &Value| value.as_object().unwrap().class().to_owned();
    assert_eq!(
        (class(expected), instant(expected)),
        (class(actual), instant(actual))
    );
}

/// `new $class('2016/01/01', new \DateTimeZone('UTC'))`.
fn child(class: &str, mutable: bool) -> Value {
    DateChild::value(class, immutable("2016/01/01", Some("UTC")), mutable)
}

#[test]
fn testSupportsDenormalization() {
    declare_children();
    let normalizer = DateTimeNormalizer::default();
    let supports = |ty: &str, data: &str| {
        normalizer
            .supports_denormalization(&Value::from(data), ty, None, &PhpArray::new())
            .unwrap()
    };
    let data = "2016-01-01T00:00:00+00:00";
    assert!(supports("DateTimeInterface", data));
    assert!(supports("DateTime", data));
    assert!(supports("DateTimeImmutable", data));
    assert!(supports(DATE_TIME_IMMUTABLE_CHILD, data));
    assert!(supports(DATE_TIME_CHILD, data));
    assert!(!supports("Bar", "foo"));
}

#[test]
fn testDenormalize() {
    declare_children();
    let normalizer = DateTimeNormalizer::default();
    let denormalize = |data: Value, ty: &str, context: &PhpArray| {
        normalizer.denormalize(data, ty, None, context).unwrap()
    };
    let data = || Value::from("2016-01-01T00:00:00+00:00");
    let empty = PhpArray::new();
    assert_equals(
        &immutable_value("2016/01/01", Some("UTC")),
        &denormalize(data(), "DateTimeInterface", &empty),
    );
    assert_equals(
        &immutable_value("2016/01/01", Some("UTC")),
        &denormalize(data(), "DateTimeImmutable", &empty),
    );
    assert_equals(
        &mutable_value("2016/01/01", Some("UTC")),
        &denormalize(data(), "DateTime", &empty),
    );
    assert_equals(
        &child(DATE_TIME_IMMUTABLE_CHILD, false),
        &denormalize(data(), DATE_TIME_IMMUTABLE_CHILD, &empty),
    );
    assert_equals(
        &child(DATE_TIME_IMMUTABLE_CHILD, false),
        &denormalize(data(), DATE_TIME_IMMUTABLE_CHILD, &empty),
    );
    assert_equals(
        &child(DATE_TIME_CHILD, true),
        &denormalize(data(), DATE_TIME_CHILD, &empty),
    );
    assert_equals(
        &immutable_value("2023-05-06T17:35:34.000000+0000", Some("UTC")),
        &denormalize(
            Value::Int(1_683_394_534),
            "DateTimeImmutable",
            &php_array![FORMAT_KEY => "U"],
        ),
    );
    assert_equals(
        &immutable_value("2023-05-06T17:35:34.123400+0000", Some("UTC")),
        &denormalize(
            Value::Float(1_683_394_534.123_4),
            "DateTimeImmutable",
            &php_array![FORMAT_KEY => "U.u"],
        ),
    );
}

#[test]
fn testDenormalizeAndShowDeprecationForDateTimeChild() {
    declare_children();
    let (result, deprecations) = collect(|| {
        DateTimeNormalizer::default().denormalize(
            Value::from("  2016-01-01T00:00:00+00:00  "),
            DATE_TIME_CHILD,
            None,
            &PhpArray::new(),
        )
    });
    assert_eq!(
        vec![loose_deprecation(
            "  2016-01-01T00:00:00+00:00  ",
            DATE_TIME_CHILD,
            "Y-m-d\\TH:i:sP"
        )],
        messages(&deprecations)
    );
    assert_equals(&child(DATE_TIME_CHILD, true), &result.unwrap());
}

#[rstest]
#[case("@-0.25", Value::Float(-0.25), "DateTimeImmutable", php_array![FORMAT_KEY => "U.u"])]
#[case("@-1.1", Value::Float(-1.1), "DateTime", php_array![FORMAT_KEY => "U.u"])]
#[case("@-2", Value::Float(-2.0), "DateTimeImmutable", php_array![FORMAT_KEY => "U.u"])]
#[case("@-0.9", Value::from("-1.100000"), "DateTimeImmutable", php_array![FORMAT_KEY => "U.u"])]
#[case(
    "@-1.1",
    Value::from("-1.100000"),
    "DateTimeImmutable",
    php_array![FORMAT_KEY => "U.u", CAST_KEY => "float"]
)]
#[case("@-0.25", Value::Float(-0.25), "DateTimeImmutable", php_array![FORMAT_KEY => "U.v"])]
fn testDenormalizeNegativeFractionalTimestamps(
    #[case] expected: &str,
    #[case] data: Value,
    #[case] ty: &str,
    #[case] context: PhpArray,
) {
    let actual = DateTimeNormalizer::default()
        .denormalize(data, ty, None, &context)
        .unwrap();

    assert_eq!(ty, actual.as_object().unwrap().class());
    assert_eq!(
        date_of(&immutable_value(expected, None))
            .unwrap()
            .format("U.u"),
        date_of(&actual).unwrap().format("U.u")
    );
}

#[rstest]
fn testFloatCastRoundTripThroughStringEncoders(
    #[values("csv", "xml")] format: &str,
    #[values("U.u", "U.v")] date_time_format: &str,
    #[values("@-0.25", "@-2", "@1703071202", "@1703071202.388")] date: &str,
) {
    let serializer = Serializer::new(
        vec![Arc::new(DateTimeNormalizer::default())],
        vec![
            Arc::new(CsvEncoder::default()),
            Arc::new(XmlEncoder::default()),
        ],
        PhpArray::new(),
    )
    .unwrap();
    let context = php_array![
        FORMAT_KEY => date_time_format,
        CAST_KEY => "float",
        AS_COLLECTION_KEY => false,
    ];
    let date = immutable_value(date, None);

    let text = serializer
        .serialize(&php_array!["date" => date.clone()].into(), format, &context)
        .unwrap();
    let data = serializer
        .decode(text.as_bytes(), format, &context)
        .unwrap();
    let actual = serializer
        .denormalize(
            data.as_array()
                .unwrap()
                .get(&Key::from("date"))
                .unwrap()
                .clone(),
            "DateTimeImmutable",
            Some(format),
            &context,
        )
        .unwrap();

    assert_eq!(
        date_of(&date).unwrap().format("U.u"),
        date_of(&actual).unwrap().format("U.u")
    );
}

const NOT_NORMALIZABLE: &str =
    "Symfony\\Component\\Serializer\\Exception\\NotNormalizableValueException";

/// `(new DateTimeNormalizer())->denormalize($data, $type, null, $context)`.
fn denormalized(
    data: &str,
    ty: &str,
    context: &PhpArray,
) -> php2rs_rustfony_serializer::Result<Value> {
    declare_children();
    DateTimeNormalizer::default().denormalize(Value::from(data), ty, None, context)
}

/// `->format($format)` of a denormalized `\DateTimeImmutable`.
fn formatted(data: &str, context: &PhpArray, format: &str) -> String {
    let date = denormalized(data, "DateTimeImmutable", context).unwrap();
    date_of(&date).unwrap().format(format)
}

#[test]
fn testDenormalizeDateTimeStringNotInDefaultFormatWithClassThrowingOnFormatMismatch() {
    let date = denormalized(
        "2026-03-29T01:30:00.123Z",
        THROWING_DATE_TIME_IMMUTABLE,
        &php_array![FORMAT_KEY => Value::Null],
    )
    .unwrap();

    assert_eq!(
        THROWING_DATE_TIME_IMMUTABLE,
        date.as_object().unwrap().class()
    );
    assert_eq!(
        "2026-03-29T01:30:00.123+00:00",
        DateChild::date_of(&date)
            .unwrap()
            .format("Y-m-d\\TH:i:s.vP")
    );
}

#[test]
fn testDenormalizeFormatMismatchWithClassThrowingOnFormatMismatchThrowsException() {
    let error = denormalized(
        "2016-01-01T00:00:00+00:00",
        THROWING_DATE_TIME_IMMUTABLE,
        &php_array![FORMAT_KEY => "Y-m-d|"],
    )
    .unwrap_err();

    assert!(error.is_a(NOT_NORMALIZABLE));
}

#[rstest]
#[case::february_30th_with_the_default_format(
    "2020-02-30T10:00:00+00:00",
    PhpArray::new(),
    PhpArray::new()
)]
#[case::february_29th_of_a_common_year_with_the_default_format(
    "2021-02-29T10:00:00+00:00",
    PhpArray::new(),
    PhpArray::new()
)]
#[case::april_31st_with_a_format_in_the_context(
    "2020-04-31",
    PhpArray::new(),
    php_array![FORMAT_KEY => "Y-m-d|"]
)]
#[case::april_31st_with_a_format_in_the_default_context(
    "31/04/2020",
    php_array![FORMAT_KEY => "d/m/Y|"],
    PhpArray::new()
)]
#[case::february_30th_with_a_default_format_that_the_constructor_reads_as_another_date(
    "30-02-20",
    php_array![FORMAT_KEY => "d-m-y"],
    PhpArray::new()
)]
#[case::february_31st_falling_back_to_the_constructor(
    "2020-02-31",
    PhpArray::new(),
    PhpArray::new()
)]
#[case::february_31st_falling_back_to_the_constructor_after_a_default_format_mismatch(
    "2020-02-31",
    php_array![FORMAT_KEY => "d/m/Y"],
    PhpArray::new()
)]
fn testDenormalizeNonexistentDateThrowsException(
    #[case] data: &str,
    #[case] default_context: PhpArray,
    #[case] context: PhpArray,
) {
    let error = DateTimeNormalizer::new(&default_context)
        .denormalize(Value::from(data), "DateTimeImmutable", None, &context)
        .unwrap_err();

    assert!(error.is_a(NOT_NORMALIZABLE));
}

#[test]
fn testDenormalizeNonexistentDateWithClassParsingAnotherDateInConstructorThrowsException() {
    let error = denormalized(
        "2020-02-30",
        REPARSING_DATE_TIME_IMMUTABLE,
        &PhpArray::new(),
    )
    .unwrap_err();

    assert!(error.is_a(NOT_NORMALIZABLE));
    assert!(error.get_message().contains("The parsed date was invalid"));
}

#[test]
fn testDenormalizeNonexistentDateMessageContainsTheWarning() {
    let error = denormalized(
        "2020-04-31",
        "DateTimeImmutable",
        &php_array![FORMAT_KEY => "Y-m-d|"],
    )
    .unwrap_err();

    assert!(error.is_a(NOT_NORMALIZABLE));
    assert!(error.get_message().contains("The parsed date was invalid"));
}

#[test]
fn testDenormalizeTrailingDataWithThePlusModifierIsAccepted() {
    let data = "2020-01-01 trailing";
    let context = php_array![FORMAT_KEY => "Y-m-d+"];
    assert_eq!("2020-01-01", formatted(data, &context, "Y-m-d"));
    let date = DateTimeNormalizer::new(&context)
        .denormalize(Value::from(data), "DateTime", None, &PhpArray::new())
        .unwrap();
    assert_eq!("2020-01-01", date_of(&date).unwrap().format("Y-m-d"));
}

#[rstest]
#[case::leap_second("2016-12-31T23:59:60+00:00", "2017-01-01T00:00:00+00:00")]
#[case::end_of_day("2020-01-01T24:00:00+00:00", "2020-01-02T00:00:00+00:00")]
fn testDenormalizeLeapSecondAndEndOfDayAreAccepted(#[case] data: &str, #[case] expected: &str) {
    assert_eq!(
        expected,
        formatted(data, &PhpArray::new(), "Y-m-d\\TH:i:sP")
    );
}

#[rstest]
#[case::default_format("2020-02-29T10:00:00+00:00", PhpArray::new(), "2020-02-29")]
#[case::format("2020-04-30", php_array![FORMAT_KEY => "Y-m-d|"], "2020-04-30")]
#[case::constructor("2020-02-29", php_array![FORMAT_KEY => Value::Null], "2020-02-29")]
fn testDenormalizeLastDayOfMonthIsAccepted(
    #[case] data: &str,
    #[case] context: PhpArray,
    #[case] expected: &str,
) {
    assert_eq!(expected, formatted(data, &context, "Y-m-d"));
}

#[rstest]
#[case::with_a_dash("2020-060", "2020-02-29")]
#[case::without_a_dash("2021365", "2021-12-31")]
fn testDenormalizeOrdinalDateIsAccepted(#[case] data: &str, #[case] expected: &str) {
    assert_eq!(
        expected,
        formatted(data, &php_array![FORMAT_KEY => Value::Null], "Y-m-d")
    );
}
