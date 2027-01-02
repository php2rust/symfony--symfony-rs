//! DateTimeValueResolverTest.php at symfony/http-kernel v8.2.3, with
//! the `FooDateTime` fixture class declared to the resolver.
//!
//! The default timezone is per thread in this port, so a test sets it
//! without a lock; each test thread starts from the process default.
//!
//! Upstream: symfony/http-kernel Tests/Controller/ArgumentResolver/DateTimeValueResolverTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::object::date_of;
use php2rs_compatibility_tools::date::{
    DateTimeImmutable, date_default_timezone_get, date_default_timezone_set,
};
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpObject, Value};
use php2rs_rustfony_http_kernel::argument_resolver::ValueResolverInterface;
use php2rs_rustfony_http_kernel::controller_metadata::ArgumentMetadata;
use php2rs_rustfony_http_kernel::date_time_value_resolver::{
    DateClassFactory, DateTimeValueResolver, MapDateTime, ResolverClock,
};
use php2rs_rustfony_http_kernel::exception::{HttpException, message_of};
use rstest::{fixture, rstest};
use symfony_clock::{MockClock, TimeZoneInput};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;

const FOO_DATE_TIME: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\Controller\\ArgumentResolver\\FooDateTime";

const IMMUTABLE: &str = "DateTimeImmutable";
const DATE_POINT: &str = "Symfony\\Component\\Clock\\DatePoint";
const THROWING: &str = "Symfony\\Component\\HttpKernel\\Tests\\Controller\\ArgumentResolver\\ThrowingDateTimeImmutable";

/// `class FooDateTime extends \DateTimeImmutable {}`.
#[derive(Debug, Clone)]
struct FooDateTime(DateTimeImmutable);

impl PhpObject for FooDateTime {
    fn class(&self) -> &str {
        FOO_DATE_TIME
    }

    fn properties(&self) -> PhpArray {
        Value::new_object(self.0.clone())
            .as_object()
            .map_or_else(PhpArray::new, |o| o.properties())
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [FOO_DATE_TIME, "DateTimeImmutable", "DateTimeInterface"]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }
}

/// The classes `getClasses()` gives.
#[derive(Debug, Clone, Copy)]
enum Class {
    Interface,
    DateTime,
    Foo,
}

impl Class {
    fn name(self) -> &'static str {
        match self {
            Self::Interface => "DateTimeInterface",
            Self::DateTime => "DateTime",
            Self::Foo => FOO_DATE_TIME,
        }
    }
}

/// The date a result holds, whatever its class.
fn date(value: &Value) -> DateTimeImmutable {
    date_of(value)
        .or_else(|| {
            value
                .as_object()
                .and_then(|o| o.downcast_ref::<FooDateTime>())
                .map(|fixture| fixture.0.clone())
        })
        .unwrap()
}

/// `$results[0] instanceof $class`.
fn instance_of(value: &Value, class: &str) -> bool {
    value.as_object().is_some_and(|o| o.instance_of(class))
}

/// `new DateTimeValueResolver($clock)`, knowing `FooDateTime`.
fn resolver(clock: Option<ResolverClock>) -> DateTimeValueResolver {
    DateTimeValueResolver::new(clock).with_class(
        FOO_DATE_TIME,
        Arc::new(|date| Value::new_object(FooDateTime(date))),
    )
}

/// `new MockClock($now, $timezone)`.
fn mock_clock(now: &str, timezone: Option<&str>) -> ResolverClock {
    Arc::new(MockClock::new(now, timezone.map(TimeZoneInput::Name)).unwrap())
}

/// `setUp()` / `tearDown()`: the default timezone is restored after the
/// test.
struct DefaultTimezone(String);

impl Drop for DefaultTimezone {
    fn drop(&mut self) {
        assert!(date_default_timezone_set(&self.0));
    }
}

#[fixture]
fn default_timezone() -> DefaultTimezone {
    DefaultTimezone(date_default_timezone_get().get_name())
}

/// `requestWithAttributes($attributes)`.
fn request_with_attributes(attributes: Vec<(&str, Value)>) -> RequestHandle {
    let request = Handle::new(Request::create("/").unwrap());
    request.with_mut(|r| {
        for (name, value) in attributes {
            r.attributes_mut().set(name, value);
        }
    });
    request
}

/// `new ArgumentMetadata('dummy', $class, false, false, null, $isNullable, $attributes)`.
fn argument(class: &str, is_nullable: bool, attributes: Vec<Value>) -> ArgumentMetadata {
    ArgumentMetadata::new(
        "dummy",
        Some(class),
        false,
        false,
        Value::Null,
        is_nullable,
        attributes,
        "n/a",
    )
}

fn resolve(
    resolver: &DateTimeValueResolver,
    argument: &ArgumentMetadata,
    value: Value,
) -> Vec<Value> {
    resolver
        .resolve(&request_with_attributes(vec![("dummy", value)]), argument)
        .unwrap()
}

#[rstest]
fn testUnsupportedArgument() {
    let argument = ArgumentMetadata::simple("dummy", Some("stdClass"), false, false, Value::Null);
    assert_eq!(
        resolve(&resolver(None), &argument, Value::string("now")).len(),
        0
    );
}

/// `getTimeZones()`, set as the test does.
fn time_zone_resolver(timezone: &str, with_clock: bool) -> DateTimeValueResolver {
    assert!(date_default_timezone_set(if with_clock {
        "UTC"
    } else {
        timezone
    }));
    resolver(with_clock.then(|| mock_clock("now", Some(timezone))))
}

/// One result of `$class`, as `[class, zone name, format]`.
fn described(results: &[Value], class: &str, format: &str) -> (usize, bool, String, String) {
    let first = results.first().cloned().unwrap_or(Value::Null);
    let described = date_of(&first).or_else(|| {
        first
            .as_object()
            .and_then(|o| o.downcast_ref::<FooDateTime>())
            .map(|fixture| fixture.0.clone())
    });
    (
        results.len(),
        instance_of(&first, class),
        described
            .as_ref()
            .map_or_else(String::new, |d| d.get_timezone().get_name()),
        described.map_or_else(String::new, |d| d.format(format)),
    )
}

#[rstest]
fn testFullDate(
    #[values(("UTC", false), ("Pacific/Honolulu", false), ("America/Toronto", false), ("UTC", true), ("Pacific/Honolulu", true), ("America/Toronto", true))]
    zone: (&str, bool),
    default_timezone: DefaultTimezone,
) {
    let _restore = default_timezone;
    let (timezone, with_clock) = zone;
    let resolver = time_zone_resolver(timezone, with_clock);
    let argument = ArgumentMetadata::simple(
        "dummy",
        Some("DateTimeImmutable"),
        false,
        false,
        Value::Null,
    );
    let results = resolve(&resolver, &argument, Value::string("2012-07-21 00:00:00"));
    assert_eq!(
        described(&results, "DateTimeImmutable", "Y-m-d H:i:s"),
        (
            1,
            true,
            timezone.to_owned(),
            "2012-07-21 00:00:00".to_owned()
        )
    );
}

#[rstest]
fn testUnixTimestamp(
    #[values(("UTC", false), ("Pacific/Honolulu", false), ("America/Toronto", false), ("UTC", true), ("Pacific/Honolulu", true), ("America/Toronto", true))]
    zone: (&str, bool),
    default_timezone: DefaultTimezone,
) {
    let _restore = default_timezone;
    let (timezone, with_clock) = zone;
    let resolver = time_zone_resolver(timezone, with_clock);
    let argument = ArgumentMetadata::simple(
        "dummy",
        Some("DateTimeImmutable"),
        false,
        false,
        Value::Null,
    );
    let results = resolve(&resolver, &argument, Value::string("989541720"));
    // Timestamps are UTC
    assert_eq!(
        described(&results, "DateTimeImmutable", "Y-m-d H:i:s"),
        (
            1,
            true,
            "+00:00".to_owned(),
            "2001-05-11 00:42:00".to_owned()
        )
    );
}

#[rstest]
fn testNullableWithEmptyAttribute() {
    let argument = argument("DateTimeImmutable", true, Vec::new());
    let results = resolve(&resolver(None), &argument, Value::string(""));
    assert!(matches!(results.as_slice(), [Value::Null]));
}

#[rstest]
fn testNow(
    #[values(Class::Interface, Class::DateTime, Class::Foo)] class: Class,
    default_timezone: DefaultTimezone,
) {
    let _restore = default_timezone;
    assert!(date_default_timezone_set("Pacific/Honolulu"));
    let argument = argument(class.name(), false, Vec::new());
    let results = resolve(&resolver(None), &argument, Value::Null);
    let (count, is_instance, zone, _) = described(&results, class.name(), "");
    let seconds = DateTimeImmutable::now().get_timestamp() - date(&results[0]).get_timestamp();
    assert_eq!(
        (count, is_instance, zone, seconds),
        (1, true, "Pacific/Honolulu".to_owned(), 0)
    );
}

#[rstest]
fn testNowWithClock(
    #[values(Class::Interface, Class::DateTime, Class::Foo)] class: Class,
    default_timezone: DefaultTimezone,
) {
    let _restore = default_timezone;
    assert!(date_default_timezone_set("Pacific/Honolulu"));
    let clock = mock_clock("2022-02-20 22:20:02", None);
    let argument = argument(class.name(), false, Vec::new());
    let results = resolve(&resolver(Some(clock.clone())), &argument, Value::Null);
    let (count, is_instance, zone, _) = described(&results, class.name(), "");
    // assertEquals() compares two dates by their instant.
    let now = clock.now();
    let result = date(&results[0]);
    assert_eq!(
        (count, is_instance, zone, result.format("U.u")),
        (1, true, "UTC".to_owned(), now.format("U.u"))
    );
}

#[rstest]
fn testPreviouslyConvertedAttribute(
    #[values(Class::Interface, Class::DateTime, Class::Foo)] class: Class,
) {
    let datetime = DateTimeImmutable::now();
    let argument = argument(class.name(), true, Vec::new());
    let results = resolve(
        &resolver(None),
        &argument,
        Value::new_object(datetime.clone()),
    );
    // The value is the same, but the class can be modified.
    let (count, is_instance, _, _) = described(&results, class.name(), "");
    assert_eq!(
        (count, is_instance, date(&results[0]).format("U.u e")),
        (1, true, datetime.format("U.u e"))
    );
}

#[rstest]
fn testCustomClass(default_timezone: DefaultTimezone) {
    let _restore = default_timezone;
    assert!(date_default_timezone_set("UTC"));
    let argument =
        ArgumentMetadata::simple("dummy", Some(FOO_DATE_TIME), false, false, Value::Null);
    let results = resolve(
        &resolver(None),
        &argument,
        Value::string("2016-09-08 00:00:00"),
    );
    let (count, is_instance, _, formatted) = described(&results, FOO_DATE_TIME, "Y-m-d H:i:sP");
    assert_eq!(
        (count, is_instance, formatted),
        (1, true, "2016-09-08 00:00:00+00:00".to_owned())
    );
}

#[rstest]
fn testDateTimeImmutable(
    #[values(("UTC", false), ("Pacific/Honolulu", false), ("America/Toronto", false), ("UTC", true), ("Pacific/Honolulu", true), ("America/Toronto", true))]
    zone: (&str, bool),
    default_timezone: DefaultTimezone,
) {
    let _restore = default_timezone;
    let (timezone, with_clock) = zone;
    let resolver = time_zone_resolver(timezone, with_clock);
    let argument = ArgumentMetadata::simple(
        "dummy",
        Some("DateTimeImmutable"),
        false,
        false,
        Value::Null,
    );
    let results = resolve(
        &resolver,
        &argument,
        Value::string("2016-09-08 00:00:00 +05:00"),
    );
    // Input timezone
    assert_eq!(
        described(&results, "DateTimeImmutable", "Y-m-d H:i:s"),
        (
            1,
            true,
            "+05:00".to_owned(),
            "2016-09-08 00:00:00".to_owned()
        )
    );
}

#[rstest]
fn testWithFormat(
    #[values(("UTC", false), ("Pacific/Honolulu", false), ("America/Toronto", false), ("UTC", true), ("Pacific/Honolulu", true), ("America/Toronto", true))]
    zone: (&str, bool),
    default_timezone: DefaultTimezone,
) {
    let _restore = default_timezone;
    let (timezone, with_clock) = zone;
    let resolver = time_zone_resolver(timezone, with_clock);
    let argument = argument(
        "DateTimeInterface",
        false,
        vec![MapDateTime::new(Some("m-d-y H:i:s")).object()],
    );
    let results = resolve(&resolver, &argument, Value::string("09-08-16 12:34:56"));
    assert_eq!(
        described(&results, "DateTimeImmutable", "Y-m-d H:i:s"),
        (
            1,
            true,
            timezone.to_owned(),
            "2016-09-08 12:34:56".to_owned()
        )
    );
}

#[rstest]
#[case::yesterday(Class::Interface, "yesterday", "2022-02-19 00:00:00.000000")]
#[case::plus_one_hour(Class::DateTime, "+1 hour", "2022-02-20 23:20:02.123456")]
#[case::noon(Class::Foo, "noon", "2022-02-20 12:00:00.000000")]
#[case::first_day_of_next_month(
    Class::Interface,
    "first day of next month",
    "2022-03-01 22:20:02.123456"
)]
#[case::full_date(Class::Interface, "2016-09-08", "2016-09-08 00:00:00.000000")]
#[case::full_date_plus_one_hour(
    Class::Interface,
    "2016-09-08 +1 hour",
    "2016-09-08 01:00:00.000000"
)]
#[case::end_of_day(Class::Interface, "2016-09-08 24:00", "2016-09-09 00:00:00.000000")]
#[case::day_of_year(Class::Interface, "2016-060", "2016-02-29 00:00:00.000000")]
#[case::last_day_of_february(
    Class::Interface,
    "last day of february",
    "2022-02-28 00:00:00.000000"
)]
fn testRelativeDateWithClock(
    #[case] class: Class,
    #[case] value: &str,
    #[case] expected: &str,
    default_timezone: DefaultTimezone,
) {
    let _restore = default_timezone;
    assert!(date_default_timezone_set("UTC"));
    let resolver = resolver(Some(mock_clock(
        "2022-02-20 22:20:02.123456",
        Some("Pacific/Honolulu"),
    )));
    let argument = argument(class.name(), false, Vec::new());
    let results = resolve(&resolver, &argument, Value::string(value));
    assert_eq!(
        described(&results, class.name(), "Y-m-d H:i:s.u"),
        (1, true, "Pacific/Honolulu".to_owned(), expected.to_owned())
    );
}

#[rstest]
#[case::month_day(
    "2018-11-04 16:00:00",
    "America/Sao_Paulo",
    "Sep 8",
    "2018-09-08 00:00:00 -03:00"
)]
#[case::month_day_plus_one_hour(
    "2018-11-04 16:00:00",
    "America/Sao_Paulo",
    "Sep 8 +1 hour",
    "2018-09-08 01:00:00 -03:00"
)]
#[case::full_date(
    "2018-11-04 16:00:00",
    "America/Sao_Paulo",
    "2016-09-08",
    "2016-09-08 00:00:00 -03:00"
)]
#[case::ambiguous_time(
    "2026-07-01 12:00:00",
    "Europe/Paris",
    "2025-10-26 02:30",
    "2025-10-26 02:30:00 +01:00"
)]
fn testDateWithClockAroundDstChanges(
    #[case] now: &str,
    #[case] timezone: &str,
    #[case] value: &str,
    #[case] expected: &str,
    default_timezone: DefaultTimezone,
) {
    let _restore = default_timezone;
    assert!(date_default_timezone_set("UTC"));
    let resolver = resolver(Some(mock_clock(now, Some(timezone))));
    let argument = ArgumentMetadata::simple(
        "dummy",
        Some("DateTimeImmutable"),
        false,
        false,
        Value::Null,
    );
    let results = resolve(&resolver, &argument, Value::string(value));
    let (count, _, _, formatted) = described(&results, "DateTimeImmutable", "Y-m-d H:i:s P");
    assert_eq!((count, formatted), (1, expected.to_owned()));
}

#[rstest]
#[case::time(Class::Interface, "H:i", "10:30", "2022-02-20 10:30:00.000000")]
#[case::date(Class::DateTime, "Y-m-d", "2016-09-08", "2016-09-08 22:20:02.000000")]
#[case::day(Class::Foo, "d", "05", "2022-02-05 22:20:02.000000")]
#[case::reset(Class::Interface, "Y-m-d|", "2016-09-08", "2016-09-08 00:00:00.000000")]
fn testWithFormatAndClock(
    #[case] class: Class,
    #[case] format: &str,
    #[case] value: &str,
    #[case] expected: &str,
    default_timezone: DefaultTimezone,
) {
    let _restore = default_timezone;
    assert!(date_default_timezone_set("UTC"));
    let resolver = resolver(Some(mock_clock(
        "2022-02-20 22:20:02.123456",
        Some("Pacific/Honolulu"),
    )));
    let argument = argument(
        class.name(),
        false,
        vec![MapDateTime::new(Some(format)).object()],
    );
    let results = resolve(&resolver, &argument, Value::string(value));
    assert_eq!(
        described(&results, class.name(), "Y-m-d H:i:s.u"),
        (1, true, "Pacific/Honolulu".to_owned(), expected.to_owned())
    );
}

#[rstest]
#[case::invalid_date(IMMUTABLE, None, "Invalid DateTime Format")]
#[case::nonexistent_date(IMMUTABLE, None, "2021-02-29")]
#[case::nonexistent_date_with_date_point(DATE_POINT, None, "2021-02-29")]
#[case::invalid_format(IMMUTABLE, Some("d.m.Y"), "2012-07-21")]
#[case::invalid_ymd_format(IMMUTABLE, Some("Y-m-d"), "2012-21-07")]
#[case::invalid_format_with_date_point(DATE_POINT, Some("d.m.Y"), "2012-07-21")]
#[case::invalid_format_with_a_class_that_throws(THROWING, Some("d.m.Y"), "2012-07-21")]
#[case::null_byte_with_format(IMMUTABLE, Some("Y-m-d"), "2012-07-21\0")]
fn test404Exception(#[case] class: &str, #[case] format: Option<&str>, #[case] value: &str) {
    let attributes = format.map_or_else(Vec::new, |format| {
        vec![MapDateTime::new(Some(format)).object()]
    });
    let argument = argument(class, false, attributes);
    // `createFromFormat()` of both classes throws where its parent gives
    // `false`; the resolver reads the date before it makes the object
    let factory: DateClassFactory = Arc::new(Value::new_object);
    let error = resolver(None)
        .with_class(DATE_POINT, Arc::clone(&factory))
        .with_class(THROWING, factory)
        .resolve(
            &request_with_attributes(vec![("dummy", Value::string(value))]),
            &argument,
        )
        .unwrap_err();
    let status = error
        .downcast_ref::<HttpException>()
        .map(HttpException::get_status_code);
    assert_eq!(
        (status, message_of(&*error).to_string_lossy().into_owned()),
        (
            Some(404),
            "Invalid date given for parameter \"dummy\".".to_owned()
        )
    );
}

#[rstest]
#[case::string_zero(Value::string("0"), (false, false), None, "1970-01-01 00:00:00", "+00:00")]
#[case::int_zero(Value::Int(0), (false, false), None, "1970-01-01 00:00:00", "+00:00")]
#[case::nullable_string_zero(Value::string("0"), (true, false), None, "1970-01-01 00:00:00", "+00:00")]
#[case::nullable_int_zero(Value::Int(0), (true, false), None, "1970-01-01 00:00:00", "+00:00")]
#[case::string_zero_with_clock(Value::string("0"), (false, true), None, "1970-01-01 00:00:00", "+00:00")]
#[case::string_zero_with_u_format_and_clock(Value::string("0"), (false, true), Some("U"), "1970-01-01 00:00:00", "+00:00")]
#[case::int_zero_with_u_format_and_clock(Value::Int(0), (false, true), Some("U"), "1970-01-01 00:00:00", "+00:00")]
#[case::string_zero_with_g_format_and_clock(Value::string("0"), (false, true), Some("G"), "2022-02-20 00:00:00", "Pacific/Honolulu")]
fn testZeroValue(
    #[case] value: Value,
    #[case] (nullable, with_clock): (bool, bool),
    #[case] format: Option<&str>,
    #[case] expected: &str,
    #[case] expected_timezone: &str,
) {
    let _default_timezone = default_timezone();
    assert!(date_default_timezone_set("UTC"));
    let clock = with_clock.then(|| mock_clock("2022-02-20 22:20:02", Some("Pacific/Honolulu")));
    let attributes = format.map_or_else(Vec::new, |format| {
        vec![MapDateTime::new(Some(format)).object()]
    });
    let argument = argument("DateTimeImmutable", nullable, attributes);

    let results = resolve(&resolver(clock), &argument, value);

    assert_eq!(1, results.len());
    assert!(instance_of(&results[0], "DateTimeInterface"));
    assert_eq!(
        expected_timezone,
        date(&results[0]).get_timezone().get_name()
    );
    assert_eq!(expected, date(&results[0]).format("Y-m-d H:i:s"));
}
