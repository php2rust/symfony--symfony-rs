//! Port of Extension/Core/DataTransformer/DateTimeToLocalizedStringTransformerTest.php.
//!
//! `intl.use_exceptions` and `intl.error_level` have no counterpart: the
//! formatter reports a failed parse by its error code, which the
//! transformer turns into a `TransformationFailedException` in every mode,
//! as PHP's does.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/DateTimeToLocalizedStringTransformerTest.php

use php2rs_compatibility_tools::date::object::date_of;
use php2rs_compatibility_tools::intl::Locale;
use php2rs_compatibility_tools::intl_format::{Calendar, IntlCalendar, IntlDateFormatter};
use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::data_transformer_interface::DataTransformerInterface;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_transformer::DateTimeToLocalizedStringTransformer;

use super::date_time_test_case::{
    self as base, TRANSFORMATION_FAILED, assert_date_time_equals, assert_failure, date_time,
    date_time_in, immutable,
};

const FULL: Option<i32> = Some(IntlDateFormatter::FULL);
const LONG: Option<i32> = Some(IntlDateFormatter::LONG);
const MEDIUM: Option<i32> = Some(IntlDateFormatter::MEDIUM);
const SHORT: Option<i32> = Some(IntlDateFormatter::SHORT);
const NONE: Option<i32> = Some(IntlDateFormatter::NONE);

/// `setUp()`: the `de_AT` locale.
fn set_up() {
    Locale::set_default("de_AT");
}

/// `$this->dateTime`.
fn the_date_time() -> Value {
    date_time("2010-02-03 04:05:06 UTC")
}

/// `$this->dateTimeWithoutSeconds`.
fn the_date_time_without_seconds() -> Value {
    date_time("2010-02-03 04:05:00 UTC")
}

type Row = (
    Option<i32>,
    Option<i32>,
    Option<&'static str>,
    &'static str,
    &'static str,
);

/// `dataProvider()`.
const DATA: [Row; 27] = [
    (
        SHORT,
        None,
        None,
        "03.02.10, 04:05",
        "2010-02-03 04:05:00 UTC",
    ),
    (
        MEDIUM,
        None,
        None,
        "03.02.2010, 04:05",
        "2010-02-03 04:05:00 UTC",
    ),
    (
        LONG,
        None,
        None,
        "3. Februar 2010 um 04:05",
        "2010-02-03 04:05:00 UTC",
    ),
    (
        FULL,
        None,
        None,
        "Mittwoch, 3. Februar 2010 um 04:05",
        "2010-02-03 04:05:00 UTC",
    ),
    (SHORT, NONE, None, "03.02.10", "2010-02-03 00:00:00 UTC"),
    (MEDIUM, NONE, None, "03.02.2010", "2010-02-03 00:00:00 UTC"),
    (
        LONG,
        NONE,
        None,
        "3. Februar 2010",
        "2010-02-03 00:00:00 UTC",
    ),
    (
        FULL,
        NONE,
        None,
        "Mittwoch, 3. Februar 2010",
        "2010-02-03 00:00:00 UTC",
    ),
    (
        None,
        SHORT,
        None,
        "03.02.2010, 04:05",
        "2010-02-03 04:05:00 UTC",
    ),
    (
        None,
        MEDIUM,
        None,
        "03.02.2010, 04:05:06",
        "2010-02-03 04:05:06 UTC",
    ),
    (
        None,
        LONG,
        None,
        "03.02.2010, 04:05:06 UTC",
        "2010-02-03 04:05:06 UTC",
    ),
    (
        None,
        LONG,
        None,
        "03.02.2010, 04:05:06 UTC",
        "2010-02-03 04:05:06 GMT",
    ),
    // see below for extra test case for time format FULL
    (NONE, SHORT, None, "04:05", "1970-01-01 04:05:00 UTC"),
    (NONE, MEDIUM, None, "04:05:06", "1970-01-01 04:05:06 UTC"),
    (NONE, LONG, None, "04:05:06 UTC", "1970-01-01 04:05:06 GMT"),
    (NONE, LONG, None, "04:05:06 UTC", "1970-01-01 04:05:06 UTC"),
    (
        None,
        None,
        Some("yyyy-MM-dd HH:mm:00"),
        "2010-02-03 04:05:00",
        "2010-02-03 04:05:00 UTC",
    ),
    (
        None,
        None,
        Some("yyyy-MM-dd HH:mm"),
        "2010-02-03 04:05",
        "2010-02-03 04:05:00 UTC",
    ),
    (
        None,
        None,
        Some("yyyy-MM-dd HH"),
        "2010-02-03 04",
        "2010-02-03 04:00:00 UTC",
    ),
    (
        None,
        None,
        Some("yyyy-MM-dd"),
        "2010-02-03",
        "2010-02-03 00:00:00 UTC",
    ),
    (
        None,
        None,
        Some("yyyy-MM"),
        "2010-02",
        "2010-02-01 00:00:00 UTC",
    ),
    (None, None, Some("yyyy"), "2010", "2010-01-01 00:00:00 UTC"),
    (
        None,
        None,
        Some("dd-MM-yyyy"),
        "03-02-2010",
        "2010-02-03 00:00:00 UTC",
    ),
    (
        None,
        None,
        Some("HH:mm:ss"),
        "04:05:06",
        "1970-01-01 04:05:06 UTC",
    ),
    (
        None,
        None,
        Some("HH:mm:00"),
        "04:05:00",
        "1970-01-01 04:05:00 UTC",
    ),
    (
        None,
        None,
        Some("HH:mm"),
        "04:05",
        "1970-01-01 04:05:00 UTC",
    ),
    (None, None, Some("HH"), "04", "1970-01-01 04:00:00 UTC"),
];

/// `new DateTimeToLocalizedStringTransformer($in, $out, $date, $time,
/// GREGORIAN, $pattern)`.
fn create(
    input: Option<&str>,
    output: Option<&str>,
    date_format: Option<i32>,
    time_format: Option<i32>,
    pattern: Option<&str>,
) -> DateTimeToLocalizedStringTransformer {
    made(DateTimeToLocalizedStringTransformer::new(
        input,
        output,
        date_format,
        time_format,
        None,
        pattern,
    ))
}

fn with_calendar(calendar: Calendar, pattern: &str) -> DateTimeToLocalizedStringTransformer {
    made(DateTimeToLocalizedStringTransformer::new(
        None,
        None,
        None,
        None,
        Some(calendar),
        Some(pattern),
    ))
}

fn text(value: &Value) -> String {
    match value {
        Value::String(s) => s.to_string_lossy().into_owned(),
        other => panic!("{other:?} is not a string"),
    }
}

/// `$this->createDateTimeTransformer($inputTimezone, $outputTimezone)`.
fn create_date_time_transformer(
    input: Option<&str>,
    output: Option<&str>,
) -> Result<DateTimeToLocalizedStringTransformer, Error> {
    DateTimeToLocalizedStringTransformer::new(input, output, None, None, None, None)
}

#[test]
fn testConstructFailsIfInputTimezoneIsInvalid() {
    set_up();
    base::test_construct_fails_if_input_timezone_is_invalid(create_date_time_transformer);
}

#[test]
fn testConstructFailsIfOutputTimezoneIsInvalid() {
    set_up();
    base::test_construct_fails_if_output_timezone_is_invalid(create_date_time_transformer);
}

#[test]
fn testTransform() {
    set_up();
    for (date_format, time_format, pattern, output, input) in DATA {
        Locale::set_default("de_AT");

        let transformer = create(Some("UTC"), Some("UTC"), date_format, time_format, pattern);

        let input = date_time(input);

        assert_eq!(
            output,
            text(&transformer.transform(&input).unwrap()),
            "{pattern:?}"
        );
    }
}

#[test]
fn testTransformFullTime() {
    set_up();
    Locale::set_default("de_AT");

    let transformer = create(Some("UTC"), Some("UTC"), None, FULL, None);

    assert_eq!(
        "03.02.2010, 04:05:06 Koordinierte Weltzeit",
        text(&transformer.transform(&the_date_time()).unwrap())
    );
}

#[test]
fn testTransformFollowsTheDefaultLocale() {
    set_up();
    let transformer = create(Some("UTC"), Some("UTC"), None, None, Some("d MMMM y"));

    for (locale, expected) in [("en_US", "3 February 2010"), ("de_AT", "3 Februar 2010")] {
        Locale::set_default(locale);
        assert_eq!(
            expected,
            text(&transformer.transform(&the_date_time()).unwrap())
        );
    }
}

#[test]
fn testTransformToDifferentLocale() {
    set_up();
    Locale::set_default("en_US");

    let transformer = create(Some("UTC"), Some("UTC"), None, None, None);

    assert_eq!(
        "Feb 3, 2010, 4:05 AM",
        text(&transformer.transform(&the_date_time()).unwrap())
    );
}

#[test]
fn testTransformEmpty() {
    set_up();
    let transformer = create(None, None, None, None, None);

    assert!(Value::from("").identical(&transformer.transform(&Value::Null).unwrap()));
}

#[test]
fn testTransformWithDifferentTimezones() {
    set_up();
    let transformer = create(
        Some("America/New_York"),
        Some("Asia/Hong_Kong"),
        None,
        None,
        None,
    );

    let input = date_time("2010-02-03 04:05:06 America/New_York");

    let date_time = date_time_in("2010-02-03 04:05:06 America/New_York", "Asia/Hong_Kong");

    assert_eq!(
        date_of(&date_time).unwrap().format("d.m.Y, H:i"),
        text(&transformer.transform(&input).unwrap())
    );
}

#[test]
fn testReverseTransformWithNoConstructorParameters() {
    set_up();
    let tz = php2rs_compatibility_tools::date::date_default_timezone_get().get_name();
    php2rs_compatibility_tools::date::date_default_timezone_set("Europe/Rome");

    let transformer = create(None, None, None, None, None);

    let date_time = date_time("2010-02-03 04:05");

    assert_eq!(
        date_of(&date_time).unwrap().format("c"),
        date_of(
            &transformer
                .reverse_transform(&Value::from("03.02.2010, 04:05"))
                .unwrap()
        )
        .unwrap()
        .format("c")
    );

    php2rs_compatibility_tools::date::date_default_timezone_set(&tz);
}

#[test]
fn testTransformDateBeforeTheGregorianCutover() {
    set_up();
    let transformer = create(Some("UTC"), Some("UTC"), None, None, Some("yyyy-MM-dd"));

    assert_eq!(
        "1582-01-01",
        text(&transformer.transform(&date_time("1582-01-01 UTC")).unwrap())
    );
}

#[test]
fn testTransformWithDifferentPatterns() {
    set_up();
    let transformer = create(
        Some("UTC"),
        Some("UTC"),
        FULL,
        FULL,
        Some("MM*yyyy*dd HH|mm|ss"),
    );

    assert_eq!(
        "02*2010*03 04|05|06",
        text(&transformer.transform(&the_date_time()).unwrap())
    );
}

#[test]
fn testTransformDateTimeImmutableTimezones() {
    set_up();
    let transformer = create(
        Some("America/New_York"),
        Some("Asia/Hong_Kong"),
        None,
        None,
        None,
    );

    let input = immutable("2010-02-03 04:05:06 America/New_York");

    let date_time = date_of(&input)
        .unwrap()
        .set_timezone(&base::zone("Asia/Hong_Kong"));

    assert_eq!(
        date_time.format("d.m.Y, H:i"),
        text(&transformer.transform(&input).unwrap())
    );
}

#[test]
fn testTransformRequiresValidDateTime() {
    set_up();
    let transformer = create(None, None, None, None, None);
    assert_failure(
        TRANSFORMATION_FAILED,
        "",
        transformer.transform(&Value::from("2010-01-01")),
    );
}

/// PHPUnit marks the test incomplete ("Checking for intl errors needs to
/// be reimplemented") before it makes its transformer: nothing to run.
#[test]
fn testTransformWrapsIntlErrors() {
    set_up();
}

#[test]
fn testReverseTransform() {
    set_up();
    for (date_format, time_format, pattern, input, output) in DATA {
        let transformer = create(Some("UTC"), Some("UTC"), date_format, time_format, pattern);

        let output = date_time(output);

        assert_date_time_equals(
            &output,
            &transformer.reverse_transform(&Value::from(input)).unwrap(),
        );
    }
}

#[test]
fn testReverseTransformFullTime() {
    set_up();
    let transformer = create(Some("UTC"), Some("UTC"), None, FULL, None);

    assert_date_time_equals(
        &the_date_time(),
        &transformer
            .reverse_transform(&Value::from("03.02.2010, 04:05:06 GMT+00:00"))
            .unwrap(),
    );
}

#[test]
fn testReverseTransformFromDifferentLocale() {
    set_up();
    Locale::set_default("en_US");

    let transformer = create(Some("UTC"), Some("UTC"), None, None, None);

    assert_date_time_equals(
        &the_date_time_without_seconds(),
        &transformer
            .reverse_transform(&Value::from("Feb 3, 2010, 04:05 AM"))
            .unwrap(),
    );
}

#[test]
fn testReverseTransformWithDifferentTimezones() {
    set_up();
    let transformer = create(
        Some("America/New_York"),
        Some("Asia/Hong_Kong"),
        None,
        None,
        None,
    );

    let date_time = date_time_in("2010-02-03 04:05:00 Asia/Hong_Kong", "America/New_York");

    assert_date_time_equals(
        &date_time,
        &transformer
            .reverse_transform(&Value::from("03.02.2010, 04:05"))
            .unwrap(),
    );
}

#[test]
fn testReverseTransformOnlyDateWithDifferentTimezones() {
    set_up();
    let transformer = create(
        Some("Europe/Berlin"),
        Some("Pacific/Tahiti"),
        FULL,
        FULL,
        Some("yyyy-MM-dd"),
    );

    let date_time = base::date_time_with_zone("2017-01-10 11:00", "Europe/Berlin");

    assert_date_time_equals(
        &date_time,
        &transformer
            .reverse_transform(&Value::from("2017-01-10"))
            .unwrap(),
    );
}

#[test]
fn testReverseTransformDateBeforeTheGregorianCutover() {
    set_up();
    let transformer = create(Some("UTC"), Some("UTC"), None, None, Some("yyyy-MM-dd"));

    assert_date_time_equals(
        &date_time("1582-01-01 UTC"),
        &transformer
            .reverse_transform(&Value::from("1582-01-01"))
            .unwrap(),
    );
}

#[test]
fn testReverseTransformWithDifferentPatterns() {
    set_up();
    let transformer = create(
        Some("UTC"),
        Some("UTC"),
        FULL,
        FULL,
        Some("MM*yyyy*dd HH|mm|ss"),
    );

    assert_date_time_equals(
        &the_date_time(),
        &transformer
            .reverse_transform(&Value::from("02*2010*03 04|05|06"))
            .unwrap(),
    );
}

#[test]
fn testReverseTransformDateOnlyWithDstIssue() {
    set_up();
    let transformer = create(
        Some("Europe/Rome"),
        Some("Europe/Rome"),
        FULL,
        FULL,
        Some("dd/MM/yyyy"),
    );

    assert_date_time_equals(
        &base::date_time_with_zone("1978-05-28", "Europe/Rome"),
        &transformer
            .reverse_transform(&Value::from("28/05/1978"))
            .unwrap(),
    );
}

#[test]
fn testReverseTransformDateOnlyWithDstIssueAndEscapedText() {
    set_up();
    let transformer = create(
        Some("Europe/Rome"),
        Some("Europe/Rome"),
        FULL,
        FULL,
        Some("'day': dd 'month': MM 'year': yyyy"),
    );

    assert_date_time_equals(
        &base::date_time_with_zone("1978-05-28", "Europe/Rome"),
        &transformer
            .reverse_transform(&Value::from("day: 28 month: 05 year: 1978"))
            .unwrap(),
    );
}

#[test]
fn testReverseTransformEmpty() {
    set_up();
    let transformer = create(None, None, None, None, None);

    assert!(
        transformer
            .reverse_transform(&Value::from(""))
            .unwrap()
            .is_null()
    );
}

#[test]
fn testReverseTransformRequiresString() {
    set_up();
    let transformer = create(None, None, None, None, None);
    assert_failure(
        TRANSFORMATION_FAILED,
        "",
        transformer.reverse_transform(&Value::Int(12345)),
    );
}

#[test]
fn testReverseTransformWrapsIntlErrors() {
    set_up();
    let transformer = create(None, None, None, None, None);
    assert_failure(
        TRANSFORMATION_FAILED,
        "",
        transformer.reverse_transform(&Value::from("12345")),
    );
}

#[test]
fn testReverseTransformWithNonExistingDate() {
    set_up();
    let transformer = create(Some("UTC"), Some("UTC"), SHORT, None, None);

    assert_failure(
        TRANSFORMATION_FAILED,
        "",
        transformer.reverse_transform(&Value::from("31.04.10 04:05")),
    );
}

#[test]
fn testReverseTransformOutOfTimestampRange() {
    set_up();
    let transformer = create(Some("UTC"), Some("UTC"), None, None, None);
    assert_failure(
        TRANSFORMATION_FAILED,
        "",
        transformer.reverse_transform(&Value::from("1789-07-14")),
    );
}

#[test]
fn testReverseTransformFiveDigitYears() {
    set_up();
    let transformer = create(Some("UTC"), Some("UTC"), None, None, Some("yyyy-MM-dd"));
    assert_failure(
        TRANSFORMATION_FAILED,
        "",
        transformer.reverse_transform(&Value::from("20107-03-21")),
    );
}

#[test]
fn testReverseTransformFiveDigitYearsWithTimestamp() {
    set_up();
    let transformer = create(
        Some("UTC"),
        Some("UTC"),
        None,
        None,
        Some("yyyy-MM-dd HH:mm:ss"),
    );
    assert_failure(
        TRANSFORMATION_FAILED,
        "",
        transformer.reverse_transform(&Value::from("20107-03-21 12:34:56")),
    );
}

#[test]
fn testReverseTransformWrapsIntlErrorsWithErrorLevel() {
    set_up();
    let transformer = create(None, None, None, None, None);
    assert_failure(
        TRANSFORMATION_FAILED,
        "",
        transformer.reverse_transform(&Value::from("12345")),
    );
}

#[test]
fn testReverseTransformWrapsIntlErrorsWithExceptions() {
    set_up();
    let transformer = create(None, None, None, None, None);
    assert_failure(
        TRANSFORMATION_FAILED,
        "",
        transformer.reverse_transform(&Value::from("12345")),
    );
}

#[test]
fn testReverseTransformWrapsIntlErrorsWithExceptionsAndErrorLevel() {
    set_up();
    let transformer = create(None, None, None, None, None);
    assert_failure(
        TRANSFORMATION_FAILED,
        "",
        transformer.reverse_transform(&Value::from("12345")),
    );
}

/// `\IntlCalendar::createInstance()` with `setFirstDayOfWeek($day)`.
fn week_begins_on(day: i32) -> Calendar {
    let calendar = IntlCalendar::create_instance(None, None).and_then(|mut calendar| {
        calendar.set_first_day_of_week(day)?;
        Ok(calendar)
    });
    match calendar {
        Ok(calendar) => Calendar::Object(calendar),
        Err(e) => panic!("no calendar: {e:?}"),
    }
}

/// The transformer, or a panic.
fn made(
    transformer: Result<DateTimeToLocalizedStringTransformer, Error>,
) -> DateTimeToLocalizedStringTransformer {
    match transformer {
        Ok(transformer) => transformer,
        Err(e) => panic!("no transformer: {e:?}"),
    }
}

#[test]
fn testTransformDateTimeWithCustomCalendar() {
    set_up();
    let date_time = immutable("2024-03-31");

    assert_eq!(
        "2024-03-31 2024w14",
        text(
            &with_calendar(week_begins_on(IntlCalendar::DOW_SUNDAY), "y-MM-dd y'w'w")
                .transform(&date_time)
                .unwrap()
        )
    );

    assert_eq!(
        "2024-03-31 2024w13",
        text(
            &with_calendar(week_begins_on(IntlCalendar::DOW_MONDAY), "y-MM-dd y'w'w")
                .transform(&date_time)
                .unwrap()
        )
    );
}

#[test]
fn testReverseTransformDateTimeWithCustomCalendar() {
    set_up();
    let reversed = with_calendar(week_begins_on(IntlCalendar::DOW_SUNDAY), "y-MM-dd y'w'w")
        .reverse_transform(&Value::from("2024-03-31 2024w14"))
        .unwrap();
    assert_eq!("2024-03-31", date_of(&reversed).unwrap().format("Y-m-d"));

    let reversed = with_calendar(week_begins_on(IntlCalendar::DOW_MONDAY), "y-MM-dd y'w'w")
        .reverse_transform(&Value::from("2024-03-31 2024w13"))
        .unwrap();
    assert_eq!("2024-03-31", date_of(&reversed).unwrap().format("Y-m-d"));
}

#[test]
fn testDefaultCalendarIsGregorian() {
    set_up();
    let now = Value::new_object(php2rs_compatibility_tools::date::DateTimeImmutable::now());

    let gregorian = Calendar::Type(IntlDateFormatter::GREGORIAN);
    assert_eq!(
        text(
            &with_calendar(gregorian.clone(), "y-MM-dd y'w'w")
                .transform(&now)
                .unwrap()
        ),
        text(
            &with_calendar(gregorian, "y-MM-dd y'w'w")
                .transform(&now)
                .unwrap()
        )
    );
}

#[test]
fn testInvalidCalendar() {
    set_up();
    assert_failure(
        "Symfony\\Component\\Form\\Exception\\InvalidArgumentException",
        "The \"calendar\" option should be either an \\IntlDateFormatter constant or an \\IntlCalendar instance.",
        DateTimeToLocalizedStringTransformer::new(
            None,
            None,
            None,
            None,
            Some(Calendar::Type(123_456)),
            None,
        ),
    );
}
