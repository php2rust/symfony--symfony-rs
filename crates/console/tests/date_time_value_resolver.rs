//! Port of Symfony\Component\Console\Tests\ArgumentResolver\ValueResolver\DateTimeValueResolverTest.php.
//!
//! The commands' parameters are declared ([`Parameter`]); the
//! `FooDateTime` fixture class and `DatePoint` are declared to the
//! resolver with `with_class()`. The default timezone is per thread in
//! this port, so a test sets it without a lock; the fixture restores it.
//!
//! Upstream: symfony/console Tests/ArgumentResolver/ValueResolver/DateTimeValueResolverTest.php

#![expect(
    clippy::expect_used,
    reason = "a helper's failed step is a test failure"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::date::object::date_of;
use php2rs_compatibility_tools::date::{
    DateTimeImmutable, date_default_timezone_get, date_default_timezone_set,
};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value, php_array};
use php2rs_rustfony_console::argument_resolver::value_resolver::date_time_value_resolver::{
    DateTimeValueResolver, ResolverClock,
};
use php2rs_rustfony_console::argument_resolver::value_resolver::value_resolver_interface::ValueResolverInterface;
use php2rs_rustfony_console::attribute::argument::Argument;
use php2rs_rustfony_console::attribute::map_date_time::MapDateTime;
use php2rs_rustfony_console::attribute::option::Option as OptionAttribute;
use php2rs_rustfony_console::attribute::reflection::reflection_member::{
    FunctionSource, MemberAttribute, Parameter, ReflectionMember,
};
use php2rs_rustfony_console::exception::Result;
use php2rs_rustfony_console::input::input::Input;
use php2rs_rustfony_console::input::input_argument::{IS_ARRAY, InputArgument, OPTIONAL};
use php2rs_rustfony_console::input::input_definition::Item;
use php2rs_rustfony_console::input::input_option::{InputOption, VALUE_REQUIRED};
use rstest::{fixture, rstest};
use symfony_clock::{MockClock, TimeZoneInput};

use crate::resolver_support::{closure, input, invoke};

/// `FooDateTime::class`.
const FOO_DATE_TIME: &str =
    "Symfony\\Component\\Console\\Tests\\ArgumentResolver\\ValueResolver\\FooDateTime";
/// `DatePoint::class`.
const DATE_POINT: &str = "Symfony\\Component\\Clock\\DatePoint";

/// `class FooDateTime extends \DateTimeImmutable {}`, and `DatePoint`: a
/// declared subclass of `\DateTimeImmutable`.
#[derive(Debug, Clone)]
struct Subclass(&'static str, DateTimeImmutable);

impl PhpObject for Subclass {
    fn class(&self) -> &str {
        self.0
    }

    fn properties(&self) -> PhpArray {
        Value::new_object(self.1.clone())
            .as_object()
            .map_or_else(PhpArray::new, |o| o.properties())
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [self.0, "DateTimeImmutable", "DateTimeInterface"]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }
}

/// The classes the tests use.
#[derive(Debug, Clone, Copy)]
enum Class {
    Interface,
    DateTime,
    Immutable,
    Foo,
    DatePoint,
}

impl Class {
    fn name(self) -> &'static str {
        match self {
            Self::Interface => "DateTimeInterface",
            Self::DateTime => "DateTime",
            Self::Immutable => "DateTimeImmutable",
            Self::Foo => FOO_DATE_TIME,
            Self::DatePoint => DATE_POINT,
        }
    }
}

/// The date a result holds, whatever its class.
fn date(value: &Value) -> DateTimeImmutable {
    date_of(value)
        .or_else(|| {
            value
                .as_object()
                .and_then(|o| o.downcast_ref::<Subclass>())
                .map(|fixture| fixture.1.clone())
        })
        .expect("a date")
}

/// `$results[0] instanceof $class`.
fn instance_of(value: &Value, class: &str) -> bool {
    value.as_object().is_some_and(|o| o.instance_of(class))
}

/// `new DateTimeValueResolver($clock)`, knowing `FooDateTime` and
/// `DatePoint`.
fn resolver(clock: Option<ResolverClock>) -> DateTimeValueResolver {
    DateTimeValueResolver::new(clock)
        .with_class(
            FOO_DATE_TIME,
            Arc::new(|date| Value::new_object(Subclass(FOO_DATE_TIME, date))),
        )
        .with_class(
            DATE_POINT,
            Arc::new(|date| Value::new_object(Subclass(DATE_POINT, date))),
        )
}

/// `new MockClock($now, $timezone)`.
fn mock_clock(now: &str, timezone: Option<&str>) -> ResolverClock {
    Arc::new(MockClock::new(now, timezone.map(TimeZoneInput::Name)).expect("MockClock"))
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

/// `$resolver->resolve($name, $input, new ReflectionMember($parameter))`.
fn resolve(
    resolver: &DateTimeValueResolver,
    name: &str,
    input: &Input,
    parameter: &Parameter,
    function: &FunctionSource,
) -> Result<Vec<Value>> {
    resolver.resolve(name, input, &ReflectionMember::new(parameter, function))
}

/// `new InputArgument($name, $mode)`.
fn argument(name: &str, mode: Option<i64>) -> Item {
    InputArgument::simple(name, mode, "")
        .expect("argument")
        .into()
}

/// `new InputOption($name, null, $mode)`.
fn option(name: &str, mode: Option<i64>) -> Item {
    InputOption::simple(name, None, mode, "")
        .expect("option")
        .into()
}

/// The `created-at` argument set to `value`.
fn created_at(value: impl Into<Value>) -> Input {
    input(
        php_array!["created-at" => value.into()],
        vec![argument("created-at", None)],
    )
}

/// `fn ($type $createdAt) => null`.
fn created_at_parameter(class: &str) -> Parameter {
    Parameter::new("createdAt").typed(class)
}

/// One result, as `[count, instanceof, zone name, format]`.
fn described(results: &[Value], class: &str, format: &str) -> (usize, bool, String, String) {
    let first = results.first().cloned().unwrap_or(Value::Null);
    let described = date_of(&first).or_else(|| {
        first
            .as_object()
            .and_then(|o| o.downcast_ref::<Subclass>())
            .map(|fixture| fixture.1.clone())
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

/// `getTimeZones()`, set as the test does.
fn time_zone_resolver(timezone: &str, with_clock: bool) -> DateTimeValueResolver {
    assert!(date_default_timezone_set(if with_clock {
        "UTC"
    } else {
        timezone
    }));
    resolver(with_clock.then(|| mock_clock("now", Some(timezone))))
}

#[rstest]
fn testUnsupportedArgument() {
    let results = resolve(
        &resolver(None),
        "createdAt",
        &created_at("now"),
        &created_at_parameter("string"),
        &closure(),
    )
    .expect("resolve");
    assert_eq!(results.len(), 0);
}

#[rstest]
fn testFullDate(
    #[values(("UTC", false), ("Pacific/Honolulu", false), ("America/Toronto", false), ("UTC", true), ("Pacific/Honolulu", true), ("America/Toronto", true))]
    zone: (&str, bool),
    default_timezone: DefaultTimezone,
) {
    let _restore = default_timezone;
    let (timezone, with_clock) = zone;
    let results = resolve(
        &time_zone_resolver(timezone, with_clock),
        "createdAt",
        &created_at("2012-07-21 00:00:00"),
        &created_at_parameter("DateTimeImmutable"),
        &closure(),
    )
    .expect("resolve");
    // Default timezone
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
    let results = resolve(
        &time_zone_resolver(timezone, with_clock),
        "createdAt",
        &created_at("989541720"),
        &created_at_parameter("DateTimeImmutable"),
        &closure(),
    )
    .expect("resolve");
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
fn testNullableWithEmptyArgument() {
    let results = resolve(
        &resolver(None),
        "createdAt",
        &created_at(""),
        &created_at_parameter("?DateTimeImmutable"),
        &closure(),
    )
    .expect("resolve");
    assert!(matches!(results.as_slice(), [Value::Null]));
}

/// The optional `created-at` argument, not given.
fn no_created_at() -> Input {
    input(
        PhpArray::new(),
        vec![argument("created-at", Some(OPTIONAL))],
    )
}

#[rstest]
fn testNow(
    #[values(Class::Interface, Class::DateTime, Class::Immutable, Class::Foo)] class: Class,
    default_timezone: DefaultTimezone,
) {
    let _restore = default_timezone;
    assert!(date_default_timezone_set("Pacific/Honolulu"));
    let results = resolve(
        &resolver(None),
        "createdAt",
        &no_created_at(),
        &created_at_parameter(class.name()),
        &closure(),
    )
    .expect("resolve");
    let (count, is_instance, zone, _) = described(&results, class.name(), "");
    let seconds = DateTimeImmutable::now().get_timestamp() - date(&results[0]).get_timestamp();
    assert_eq!(
        (count, is_instance, zone, seconds),
        (1, true, "Pacific/Honolulu".to_owned(), 0)
    );
}

#[rstest]
fn testNowWithClock(
    #[values(Class::Interface, Class::DateTime, Class::Immutable, Class::Foo)] class: Class,
    default_timezone: DefaultTimezone,
) {
    let _restore = default_timezone;
    assert!(date_default_timezone_set("Pacific/Honolulu"));
    let clock = mock_clock("2022-02-20 22:20:02", None);
    let results = resolve(
        &resolver(Some(clock.clone())),
        "createdAt",
        &no_created_at(),
        &created_at_parameter(class.name()),
        &closure(),
    )
    .expect("resolve");
    let (count, is_instance, zone, _) = described(&results, class.name(), "");
    // assertEquals() compares two dates by their instant.
    assert_eq!(
        (count, is_instance, zone, date(&results[0]).format("U.u")),
        (1, true, "UTC".to_owned(), clock.now().format("U.u"))
    );
}

#[rstest]
fn testPreviouslyConvertedArgument(
    #[values(Class::Interface, Class::DateTime, Class::Immutable, Class::Foo)] class: Class,
) {
    let datetime = DateTimeImmutable::now();
    let results = resolve(
        &resolver(None),
        "createdAt",
        &created_at(Value::new_object(datetime.clone())),
        &created_at_parameter(class.name()),
        &closure(),
    )
    .expect("resolve");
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
    let results = resolve(
        &resolver(None),
        "createdAt",
        &created_at("2016-09-08 00:00:00"),
        &created_at_parameter(FOO_DATE_TIME),
        &closure(),
    )
    .expect("resolve");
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
    let results = resolve(
        &time_zone_resolver(timezone, with_clock),
        "createdAt",
        &created_at("2016-09-08 00:00:00 +05:00"),
        &created_at_parameter("DateTimeImmutable"),
        &closure(),
    )
    .expect("resolve");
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
    let parameter =
        created_at_parameter("DateTimeInterface").with(MapDateTime::format("m-d-y H:i:s"));
    let results = resolve(
        &time_zone_resolver(timezone, with_clock),
        "createdAt",
        &created_at("09-08-16 12:34:56"),
        &parameter,
        &invoke(),
    )
    .expect("resolve");
    // Default timezone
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
fn testWithOption(default_timezone: DefaultTimezone) {
    let _restore = default_timezone;
    assert!(date_default_timezone_set("UTC"));
    let input = input(
        php_array!["--created-at" => "2016-09-08 00:00:00"],
        vec![option("created-at", None)],
    );
    let parameter = created_at_parameter("DateTimeImmutable")
        .with(MapDateTime::new(None, None, Some("created-at")).expect("MapDateTime"));
    let results =
        resolve(&resolver(None), "createdAt", &input, &parameter, &invoke()).expect("resolve");
    let (count, is_instance, _, formatted) =
        described(&results, "DateTimeImmutable", "Y-m-d H:i:s");
    assert_eq!(
        (count, is_instance, formatted),
        (1, true, "2016-09-08 00:00:00".to_owned())
    );
}

/// `\DateTimeImmutable ...$dates`.
fn dates_parameter() -> Parameter {
    Parameter::new("dates")
        .typed("DateTimeImmutable")
        .variadic()
}

#[rstest]
fn testVariadic(default_timezone: DefaultTimezone) {
    let _restore = default_timezone;
    assert!(date_default_timezone_set("UTC"));
    let input = input(
        php_array!["dates" => php_array!["2016-09-08", "2016-09-09"]],
        vec![argument("dates", Some(IS_ARRAY))],
    );
    let results = resolve(
        &resolver(None),
        "dates",
        &input,
        &dates_parameter(),
        &invoke(),
    )
    .expect("resolve");
    assert_eq!(
        vec!["2016-09-08", "2016-09-09"],
        results
            .iter()
            .map(|value| date(value).format("Y-m-d"))
            .collect::<Vec<_>>()
    );
}

#[rstest]
fn testEmptyVariadic() {
    let input = input(PhpArray::new(), vec![argument("dates", Some(IS_ARRAY))]);
    let results = resolve(
        &resolver(None),
        "dates",
        &input,
        &dates_parameter(),
        &invoke(),
    )
    .expect("resolve");
    assert_eq!(results.len(), 0);
}

#[rstest]
#[case::invalid_date("Invalid DateTime Format", None)]
#[case::nonexistent_date("2021-02-29", None)]
#[case::invalid_format("2012-07-21", Some("d.m.Y"))]
#[case::invalid_ymd_format("2012-21-07", Some("Y-m-d"))]
fn testRuntimeException(#[case] value: &str, #[case] format: Option<&str>) {
    let (parameter, function) = match format {
        Some(format) => (
            created_at_parameter("DateTimeImmutable").with(MapDateTime::format(format)),
            invoke(),
        ),
        None => (created_at_parameter("DateTimeImmutable"), closure()),
    };
    let error = resolve(
        &resolver(None),
        "createdAt",
        &created_at(value),
        &parameter,
        &function,
    )
    .expect_err("RuntimeException");
    // expectExceptionMessage() checks that the message contains the text.
    assert_eq!(
        (
            error.class(),
            error
                .message()
                .contains("Invalid date given for parameter \"$createdAt\".")
        ),
        ("RuntimeException", true)
    );
}

/// The `--since` option set to `value`.
fn since(value: &str) -> Input {
    input(
        php_array!["--since" => value],
        vec![option("since", Some(VALUE_REQUIRED))],
    )
}

#[rstest]
#[case::yesterday(Class::Immutable, "yesterday", "2022-02-19 00:00:00.000000")]
#[case::plus_one_hour(Class::DateTime, "+1 hour", "2022-02-20 23:20:02.123456")]
#[case::noon(Class::Foo, "noon", "2022-02-20 12:00:00.000000")]
#[case::first_day_of_next_month(
    Class::DatePoint,
    "first day of next month",
    "2022-03-01 22:20:02.123456"
)]
#[case::full_date(Class::Interface, "2016-09-08", "2016-09-08 00:00:00.000000")]
#[case::full_date_plus_one_hour(
    Class::Interface,
    "2016-09-08 +1 hour",
    "2016-09-08 01:00:00.000000"
)]
#[case::midnight_of_the_next_day(
    Class::Interface,
    "2016-09-08 24:00",
    "2016-09-09 00:00:00.000000"
)]
#[case::day_of_the_year(Class::Interface, "2016-060", "2016-02-29 00:00:00.000000")]
#[case::last_day_of_a_month(Class::Interface, "last day of february", "2022-02-28 00:00:00.000000")]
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
    let parameter = Parameter::new("since").typed(class.name());
    let results =
        resolve(&resolver, "since", &since(value), &parameter, &closure()).expect("resolve");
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
    let parameter = Parameter::new("since").typed("DateTimeImmutable");
    let results =
        resolve(&resolver, "since", &since(value), &parameter, &closure()).expect("resolve");
    let (count, _, _, formatted) = described(&results, "DateTimeImmutable", "Y-m-d H:i:s P");
    assert_eq!((count, formatted), (1, expected.to_owned()));
}

#[rstest]
#[case::time(Class::Immutable, "H:i", "10:30", "2022-02-20 10:30:00.000000")]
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
    let input = input(php_array!["since" => value], vec![argument("since", None)]);
    let parameter = Parameter::new("since")
        .typed(class.name())
        .with(MapDateTime::format(format));
    let results = resolve(&resolver, "since", &input, &parameter, &closure()).expect("resolve");
    assert_eq!(
        described(&results, class.name(), "Y-m-d H:i:s.u"),
        (1, true, "Pacific/Honolulu".to_owned(), expected.to_owned())
    );
}

const EPOCH: (&str, &str) = ("1970-01-01 00:00:00", "+00:00");
const MIDNIGHT: (&str, &str) = ("2022-02-20 00:00:00", "Pacific/Honolulu");

#[rstest]
#[case::string_zero("0", false, None, EPOCH)]
#[case::int_zero(0, false, None, EPOCH)]
#[case::nullable_string_zero("0", false, None, EPOCH)]
#[case::nullable_int_zero(0, false, None, EPOCH)]
#[case::string_zero_with_clock("0", true, None, EPOCH)]
#[case::string_zero_with_u_format_and_clock("0", true, Some("U"), EPOCH)]
#[case::int_zero_with_u_format_and_clock(0, true, Some("U"), EPOCH)]
#[case::string_zero_with_g_format_and_clock("0", true, Some("G"), MIDNIGHT)]
fn testZeroValue(
    #[case] value: impl Into<Value>,
    #[case] with_clock: bool,
    #[case] format: Option<&str>,
    #[case] (expected, expected_timezone): (&str, &str),
    // the two nullable rows are the first two rows with this type
    #[values("DateTimeImmutable", "?DateTimeImmutable")] ty: &str,
    default_timezone: DefaultTimezone,
) {
    let _restore = default_timezone;
    assert!(date_default_timezone_set("UTC"));
    let clock = with_clock.then(|| mock_clock("2022-02-20 22:20:02", Some("Pacific/Honolulu")));
    let mut parameter = created_at_parameter(ty);
    if let Some(format) = format {
        parameter = parameter.with(MapDateTime::format(format));
    }

    let results = resolve(
        &resolver(clock),
        "createdAt",
        &created_at(value),
        &parameter,
        &closure(),
    )
    .expect("resolve");

    assert_eq!(
        described(&results, "DateTimeImmutable", "Y-m-d H:i:s"),
        (1, true, expected_timezone.to_owned(), expected.to_owned())
    );
}

/// `?\DateTimeImmutable $since` with an attribute.
fn nullable_since(attribute: impl Into<MemberAttribute>) -> Parameter {
    Parameter::new("since")
        .typed("?DateTimeImmutable")
        .with(attribute)
}

fn named_argument() -> MemberAttribute {
    Argument::named("from").into()
}

fn named_option() -> MemberAttribute {
    OptionAttribute::named("from").into()
}

fn mapped_argument() -> MemberAttribute {
    MapDateTime::new(None, Some("from"), None)
        .expect("MapDateTime")
        .into()
}

fn mapped_option() -> MemberAttribute {
    MapDateTime::new(None, None, Some("from"))
        .expect("MapDateTime")
        .into()
}

/// `$resolver->resolve('since', $input, $member)`.
fn resolve_since(input: &Input, attribute: MemberAttribute, optional: bool) -> Vec<Value> {
    let mut parameter = nullable_since(attribute);
    if optional {
        parameter = parameter.optional(Value::Null);
    }
    resolve(&resolver(None), "since", input, &parameter, &closure()).expect("resolve")
}

#[test]
fn testWithRenamedArgument() {
    let input = input(
        php_array!["from" => "2016-09-08"],
        vec![argument("from", None)],
    );
    let results = resolve_since(&input, named_argument(), false);
    assert_eq!("2016-09-08", date(&results[0]).format("Y-m-d"));
}

#[test]
fn testWithRenamedOption() {
    let input = input(
        php_array!["--from" => "2016-09-08"],
        vec![option("from", Some(VALUE_REQUIRED))],
    );
    let results = resolve_since(&input, named_option(), true);
    assert_eq!("2016-09-08", date(&results[0]).format("Y-m-d"));
}

#[test]
fn testWithSameNamedArgumentAndOption() {
    let input = input(
        php_array!["from" => "2016-09-08", "--from" => "2024-01-15"],
        vec![argument("from", None), option("from", Some(VALUE_REQUIRED))],
    );

    for (expected, attribute) in [
        ("2024-01-15", named_option()),
        ("2024-01-15", mapped_option()),
        ("2016-09-08", named_argument()),
        ("2016-09-08", mapped_argument()),
    ] {
        let results = resolve_since(&input, attribute, true);
        assert_eq!(expected, date(&results[0]).format("Y-m-d"));
    }
}

#[test]
fn testExplicitSourceDoesNotCrossFallBack() {
    let option_only = input(
        php_array!["--from" => "2024-01-15"],
        vec![option("from", Some(VALUE_REQUIRED))],
    );
    let argument_only = input(
        php_array!["from" => "2016-09-08"],
        vec![argument("from", None)],
    );

    for (input, attribute) in [
        (&option_only, mapped_argument()),
        (&option_only, named_argument()),
        (&argument_only, mapped_option()),
        (&argument_only, named_option()),
    ] {
        assert_eq!([Value::Null], *resolve_since(input, attribute, true));
    }
}

#[test]
fn testInvalidFormatWithDatePoint() {
    let parameter = created_at_parameter(DATE_POINT).with(MapDateTime::format("d.m.Y"));
    let error = resolve(
        &resolver(None),
        "createdAt",
        &created_at("2012-07-21"),
        &parameter,
        &invoke(),
    )
    .expect_err("RuntimeException");

    assert_eq!("RuntimeException", error.class());
    assert!(
        error
            .message()
            .contains("Invalid date given for parameter \"$createdAt\"."),
        "{}",
        error.message()
    );
}
