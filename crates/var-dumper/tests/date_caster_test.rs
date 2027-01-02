//! Port of Symfony\Component\VarDumper\Tests\Caster\DateCasterTest.php.
//!
//! The fixtures `DateTimeChild` (`Tests/Fixtures/DateTimeChild.php`) and
//! `NoTimezoneDate` (declared in the test file) are PHP subclasses of the
//! date classes: here objects holding their date as
//! [`PhpObject::internal_parent`]. `$interval->f` and `$interval->invert`
//! are set on the `DateInterval` fields. `provideTimeZones()` reads
//! `\extension_loaded('intl')`: [`date_caster::INTL_LOADED`].
//!
//! Upstream: symfony/var-dumper Tests/Caster/DateCasterTest.php

#![expect(
    clippy::used_underscore_binding,
    reason = "rstest passes every column of a provider, as PHPUnit does; a test leaves some unused"
)]

use std::sync::LazyLock;

use php2rs_compatibility_tools::date::object::DateTime;
use php2rs_compatibility_tools::date::{
    DatePeriod, DateTimeImmutable, DateTimeZone, PeriodEnd, PeriodInterval, RelativeInterval,
    date_default_timezone_get, date_default_timezone_set,
};
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo, Visibility};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_var_dumper::caster::caster::Caster;
use php2rs_rustfony_var_dumper::caster::date_caster;
use php2rs_rustfony_var_dumper::cloner::stub::{Stub, StubObject};
use php2rs_rustfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;
use rstest::{fixture, rstest};

const DATE_TIME_CHILD: &str = "Symfony\\Component\\VarDumper\\Tests\\Fixtures\\DateTimeChild";
const NO_TIMEZONE_DATE: &str = "Symfony\\Component\\VarDumper\\Tests\\Caster\\NoTimezoneDate";

/// `setUp()`/`tearDown()`: the default time zone is put back.
struct DefaultTimezone(String);

impl Drop for DefaultTimezone {
    fn drop(&mut self) {
        date_default_timezone_set(&self.0);
    }
}

#[fixture]
fn previous_timezone() -> DefaultTimezone {
    DefaultTimezone(date_default_timezone_get().get_name())
}

fn zone(name: &str) -> DateTimeZone {
    DateTimeZone::new(name).expect(name)
}

fn immutable(time: &str, timezone: &str) -> DateTimeImmutable {
    DateTimeImmutable::new(time, Some(&zone(timezone))).expect(time)
}

fn object(value: &Value) -> &Object {
    let Value::Object(o) = value else {
        panic!("an object");
    };
    o
}

fn assert_dump_equals(expected: &str, data: &Value, filter: i64) {
    VarDumperTestTrait::new().assert_dump_equals(&Value::from(expected), data, filter, "");
}

fn assert_dump_matches_format(expected: &str, data: &Value, filter: i64) {
    VarDumperTestTrait::new().assert_dump_matches_format(&Value::from(expected), data, filter, "");
}

fn virtual_key(name: &str) -> Key {
    Key::from(format!("\0~\0{name}").as_str())
}

/// The `ConstStub` dump the cast tests compare.
fn const_stub_dump(class: &str, value: &str) -> String {
    format!(
        concat!(
            "Symfony\\Component\\VarDumper\\Caster\\ConstStub {{\n",
            "  +type: 1\n",
            "  +class: \"{}\"\n",
            "  +value: \"{}\"\n",
            "  +cut: 0\n",
            "  +handle: 0\n",
            "  +refCount: 0\n",
            "  +position: 0\n",
            "  +attr: []\n",
            "}}"
        ),
        class, value
    )
}

/// `Caster::castObject($date, $class)`.
fn cast_object(date: &Value, class: &str) -> PhpArray {
    Caster::cast_object(object(date), class, false, None)
}

#[rstest]
#[case::zurich_dst(
    "2017-04-30 00:00:00.000000",
    "Europe/Zurich",
    "2017-04-30 00:00:00.0 Europe/Zurich (+02:00)",
    1_493_503_200,
    "Sunday, April 30, 2017%Afrom now%ADST On"
)]
#[case::zurich_no_dst(
    "2017-12-31 00:00:00.000000",
    "Europe/Zurich",
    "2017-12-31 00:00:00.0 Europe/Zurich (+01:00)",
    1_514_674_800,
    "Sunday, December 31, 2017%Afrom now%ADST Off"
)]
#[case::offset(
    "2017-04-30 00:00:00.000000",
    "+02:00",
    "2017-04-30 00:00:00.0 +02:00",
    1_493_503_200,
    "Sunday, April 30, 2017%Afrom now"
)]
#[case::us_100(
    "2017-04-30 00:00:00.100000",
    "+00:00",
    "2017-04-30 00:00:00.100 +00:00",
    1_493_510_400,
    "Sunday, April 30, 2017%Afrom now"
)]
#[case::us_120(
    "2017-04-30 00:00:00.120000",
    "+00:00",
    "2017-04-30 00:00:00.120 +00:00",
    1_493_510_400,
    "Sunday, April 30, 2017%Afrom now"
)]
#[case::us_123(
    "2017-04-30 00:00:00.123000",
    "+00:00",
    "2017-04-30 00:00:00.123 +00:00",
    1_493_510_400,
    "Sunday, April 30, 2017%Afrom now"
)]
#[case::us_1234(
    "2017-04-30 00:00:00.123400",
    "+00:00",
    "2017-04-30 00:00:00.123400 +00:00",
    1_493_510_400,
    "Sunday, April 30, 2017%Afrom now"
)]
#[case::us_12345(
    "2017-04-30 00:00:00.123450",
    "+00:00",
    "2017-04-30 00:00:00.123450 +00:00",
    1_493_510_400,
    "Sunday, April 30, 2017%Afrom now"
)]
#[case::us_123456(
    "2017-04-30 00:00:00.123456",
    "+00:00",
    "2017-04-30 00:00:00.123456 +00:00",
    1_493_510_400,
    "Sunday, April 30, 2017%Afrom now"
)]
fn testDumpDateTime(
    _previous_timezone: DefaultTimezone,
    #[case] time: &str,
    #[case] timezone: &str,
    #[case] x_date: &str,
    #[case] x_timestamp: i64,
    #[case] _x_infos: &str,
) {
    let date = DateTime::object(immutable(time, timezone));

    let x_dump = format!("DateTime @{x_timestamp} {{\n  date: {x_date}\n}}");

    assert_dump_equals(&x_dump, &date, 0);
}

#[rstest]
#[case::zurich_dst(
    "2017-04-30 00:00:00.000000",
    "Europe/Zurich",
    "2017-04-30 00:00:00.0 Europe/Zurich (+02:00)",
    1_493_503_200,
    "Sunday, April 30, 2017%Afrom now%ADST On"
)]
#[case::zurich_no_dst(
    "2017-12-31 00:00:00.000000",
    "Europe/Zurich",
    "2017-12-31 00:00:00.0 Europe/Zurich (+01:00)",
    1_514_674_800,
    "Sunday, December 31, 2017%Afrom now%ADST Off"
)]
#[case::offset(
    "2017-04-30 00:00:00.000000",
    "+02:00",
    "2017-04-30 00:00:00.0 +02:00",
    1_493_503_200,
    "Sunday, April 30, 2017%Afrom now"
)]
#[case::us_100(
    "2017-04-30 00:00:00.100000",
    "+00:00",
    "2017-04-30 00:00:00.100 +00:00",
    1_493_510_400,
    "Sunday, April 30, 2017%Afrom now"
)]
#[case::us_120(
    "2017-04-30 00:00:00.120000",
    "+00:00",
    "2017-04-30 00:00:00.120 +00:00",
    1_493_510_400,
    "Sunday, April 30, 2017%Afrom now"
)]
#[case::us_123(
    "2017-04-30 00:00:00.123000",
    "+00:00",
    "2017-04-30 00:00:00.123 +00:00",
    1_493_510_400,
    "Sunday, April 30, 2017%Afrom now"
)]
#[case::us_1234(
    "2017-04-30 00:00:00.123400",
    "+00:00",
    "2017-04-30 00:00:00.123400 +00:00",
    1_493_510_400,
    "Sunday, April 30, 2017%Afrom now"
)]
#[case::us_12345(
    "2017-04-30 00:00:00.123450",
    "+00:00",
    "2017-04-30 00:00:00.123450 +00:00",
    1_493_510_400,
    "Sunday, April 30, 2017%Afrom now"
)]
#[case::us_123456(
    "2017-04-30 00:00:00.123456",
    "+00:00",
    "2017-04-30 00:00:00.123456 +00:00",
    1_493_510_400,
    "Sunday, April 30, 2017%Afrom now"
)]
fn testDumpDateTimeImmutable(
    _previous_timezone: DefaultTimezone,
    #[case] time: &str,
    #[case] timezone: &str,
    #[case] x_date: &str,
    #[case] x_timestamp: i64,
    #[case] _x_infos: &str,
) {
    let date = Value::new_object(immutable(time, timezone));

    let x_dump = format!("DateTimeImmutable @{x_timestamp} {{\n  date: {x_date}\n}}");

    assert_dump_equals(&x_dump, &date, 0);
}

#[rstest]
#[case::zurich_dst(
    "2017-04-30 00:00:00.000000",
    "Europe/Zurich",
    "2017-04-30 00:00:00.0 Europe/Zurich (+02:00)",
    1_493_503_200,
    "Sunday, April 30, 2017%Afrom now%ADST On"
)]
#[case::zurich_no_dst(
    "2017-12-31 00:00:00.000000",
    "Europe/Zurich",
    "2017-12-31 00:00:00.0 Europe/Zurich (+01:00)",
    1_514_674_800,
    "Sunday, December 31, 2017%Afrom now%ADST Off"
)]
#[case::offset(
    "2017-04-30 00:00:00.000000",
    "+02:00",
    "2017-04-30 00:00:00.0 +02:00",
    1_493_503_200,
    "Sunday, April 30, 2017%Afrom now"
)]
#[case::us_100(
    "2017-04-30 00:00:00.100000",
    "+00:00",
    "2017-04-30 00:00:00.100 +00:00",
    1_493_510_400,
    "Sunday, April 30, 2017%Afrom now"
)]
#[case::us_120(
    "2017-04-30 00:00:00.120000",
    "+00:00",
    "2017-04-30 00:00:00.120 +00:00",
    1_493_510_400,
    "Sunday, April 30, 2017%Afrom now"
)]
#[case::us_123(
    "2017-04-30 00:00:00.123000",
    "+00:00",
    "2017-04-30 00:00:00.123 +00:00",
    1_493_510_400,
    "Sunday, April 30, 2017%Afrom now"
)]
#[case::us_1234(
    "2017-04-30 00:00:00.123400",
    "+00:00",
    "2017-04-30 00:00:00.123400 +00:00",
    1_493_510_400,
    "Sunday, April 30, 2017%Afrom now"
)]
#[case::us_12345(
    "2017-04-30 00:00:00.123450",
    "+00:00",
    "2017-04-30 00:00:00.123450 +00:00",
    1_493_510_400,
    "Sunday, April 30, 2017%Afrom now"
)]
#[case::us_123456(
    "2017-04-30 00:00:00.123456",
    "+00:00",
    "2017-04-30 00:00:00.123456 +00:00",
    1_493_510_400,
    "Sunday, April 30, 2017%Afrom now"
)]
fn testCastDateTime(
    _previous_timezone: DefaultTimezone,
    #[case] time: &str,
    #[case] timezone: &str,
    #[case] x_date: &str,
    #[case] _x_timestamp: i64,
    #[case] x_infos: &str,
) {
    let mut stub = Stub::new();
    let date = Value::new_object(immutable(time, timezone));
    let cast = date_caster::cast_date_time(
        &date,
        cast_object(&date, "DateTimeImmutable"),
        &mut stub,
        false,
        0,
    )
    .expect("castDateTime()");

    let x_dump = format!("array:1 [\n  \"\\x00~\\x00date\" => {x_date}\n]");

    assert_dump_equals(&x_dump, &Value::Array(cast.clone()), 0);

    assert_dump_matches_format(
        &const_stub_dump(x_date, &format!("%A{x_infos}%A")),
        cast.get(&virtual_key("date")).expect("date"),
        0,
    );
}

/// `class NoTimezoneDate extends \DateTime`, whose `getTimezone()`
/// returns `false`.
#[derive(Debug)]
struct NoTimezoneDate(DateTime);

impl PhpObject for NoTimezoneDate {
    fn class(&self) -> &str {
        NO_TIMEZONE_DATE
    }

    fn properties(&self) -> PhpArray {
        self.0.properties()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.0.instance_of(class)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("getTimezone") {
            return Some(Ok(Value::Bool(false)));
        }
        self.0.call_method(name, arguments)
    }

    fn internal_parent(&self) -> Option<&dyn PhpObject> {
        Some(&self.0)
    }
}

#[rstest]
#[case::us_0(
    "2017-04-30 00:00:00.000000",
    "2017-04-30 00:00:00.0 +00:00",
    "Sunday, April 30, 2017"
)]
#[case::us_100(
    "2017-04-30 00:00:00.100000",
    "2017-04-30 00:00:00.100 +00:00",
    "Sunday, April 30, 2017"
)]
#[case::us_120(
    "2017-04-30 00:00:00.120000",
    "2017-04-30 00:00:00.120 +00:00",
    "Sunday, April 30, 2017"
)]
#[case::us_123(
    "2017-04-30 00:00:00.123000",
    "2017-04-30 00:00:00.123 +00:00",
    "Sunday, April 30, 2017"
)]
#[case::us_1234(
    "2017-04-30 00:00:00.123400",
    "2017-04-30 00:00:00.123400 +00:00",
    "Sunday, April 30, 2017"
)]
#[case::us_12345(
    "2017-04-30 00:00:00.123450",
    "2017-04-30 00:00:00.123450 +00:00",
    "Sunday, April 30, 2017"
)]
#[case::us_123456(
    "2017-04-30 00:00:00.123456",
    "2017-04-30 00:00:00.123456 +00:00",
    "Sunday, April 30, 2017"
)]
fn testCastDateTimeNoTimezone(
    _previous_timezone: DefaultTimezone,
    #[case] time: &str,
    #[case] x_date: &str,
    #[case] x_infos: &str,
) {
    date_default_timezone_set("UTC");

    let mut stub = Stub::new();
    let date = Value::new_object(NoTimezoneDate(DateTime::new(
        DateTimeImmutable::new(time, None).expect(time),
    )));
    let cast =
        date_caster::cast_date_time(&date, cast_object(&date, "DateTime"), &mut stub, false, 0)
            .expect("castDateTime()");

    let x_dump = format!("array:1 [\n  \"\\x00~\\x00date\" => {x_date}\n]");

    assert_dump_equals(&x_dump, &Value::Array(cast.clone()), 0);

    assert_dump_matches_format(
        &const_stub_dump(x_date, &format!("%A{x_infos}%A")),
        cast.get(&virtual_key("date")).expect("date"),
        0,
    );
}

/// `class DateTimeChild extends \DateTimeImmutable { private $addedProperty = 'foo'; }`.
#[derive(Debug)]
struct DateTimeChild(DateTimeImmutable);

static DATE_TIME_CHILD_INFO: LazyLock<ClassInfo> = LazyLock::new(|| {
    let mut property = PropertyInfo::new("addedProperty").default_value(Value::from("foo"));
    property.visibility = Visibility::Private;
    DATE_TIME_CHILD.clone_into(&mut property.class);
    ClassInfo::new(DATE_TIME_CHILD)
        .extends_name("DateTimeImmutable")
        .implements("DateTimeInterface")
        .property(property)
});

impl PhpObject for DateTimeChild {
    fn class(&self) -> &str {
        DATE_TIME_CHILD
    }

    /// `(array)`: the private property, then the date's.
    fn properties(&self) -> PhpArray {
        let mut a = PhpArray::new();
        a.insert(
            Caster::private_key(DATE_TIME_CHILD, "addedProperty"),
            Value::from("foo"),
        );
        for (k, v) in self.0.properties().iter() {
            a.insert(k.clone(), v.clone());
        }
        a
    }

    fn instance_of(&self, class: &str) -> bool {
        self.0.instance_of(class)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.0.call_method(name, arguments)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&DATE_TIME_CHILD_INFO)
    }

    fn internal_parent(&self) -> Option<&dyn PhpObject> {
        Some(&self.0)
    }
}

#[rstest]
fn testCastDateTimeWithAdditionalChildProperty(_previous_timezone: DefaultTimezone) {
    let mut stub = Stub::new();
    let date = Value::new_object(DateTimeChild(immutable(
        "2020-02-13 00:00:00.123456",
        "Europe/Paris",
    )));
    let object_cast = cast_object(&date, DATE_TIME_CHILD);
    let date_cast = date_caster::cast_date_time(&date, object_cast, &mut stub, false, 0)
        .expect("castDateTime()");

    let x_date = "2020-02-13 00:00:00.123456 Europe/Paris (+01:00)";
    let x_info = "Thursday, February 13, 2020%Afrom now";
    let x_dump = format!(
        concat!(
            "array:2 [\n",
            "  \"\\x00Symfony\\Component\\VarDumper\\Tests\\Fixtures\\DateTimeChild\\x00addedProperty\" => \"foo\"\n",
            "  \"\\x00~\\x00date\" => {}\n",
            "]"
        ),
        x_date
    );

    assert_dump_equals(&x_dump, &Value::Array(date_cast.clone()), 0);

    assert_dump_matches_format(
        &const_stub_dump(x_date, &format!("%A{x_info}%A")),
        date_cast.get(&virtual_key("date")).expect("date"),
        0,
    );
}

/// `createInterval()`: `$interval->f = $ms` (here in microseconds) and
/// `$interval->invert = $invert`.
fn create_interval(interval_spec: &str, ms: i64, invert: bool) -> Value {
    let mut interval = DateInterval::new(interval_spec.as_bytes())
        .expect("supported")
        .expect("valid");
    interval.microsecond = ms;
    interval.invert = invert;
    Value::new_object(interval)
}

#[rstest]
#[case::zero("PT0S", 0, false, "0s", Some("0s"))]
#[case::us_100("PT0S", 100_000, false, "+ 00:00:00.100", Some("%is"))]
#[case::us_1200("PT0S", 1_200, false, "+ 00:00:00.001200", Some("%is"))]
#[case::us_10("PT0S", 10, false, "+ 00:00:00.000010", Some("%is"))]
#[case::s1("PT1S", 0, false, "+ 00:00:01.0", Some("%is"))]
#[case::m2("PT2M", 0, false, "+ 00:02:00.0", Some("%is"))]
#[case::h3("PT3H", 0, false, "+ 03:00:00.0", Some("%ss"))]
#[case::d4("P4D", 0, false, "+ 4d", Some("%ss"))]
#[case::mo5("P5M", 0, false, "+ 5m", None)]
#[case::y6("P6Y", 0, false, "+ 6y", None)]
#[case::all("P1Y2M3DT4H5M6S", 0, false, "+ 1y 2m 3d 04:05:06.0", None)]
#[case::s60("PT1M60S", 0, false, "+ 00:02:00.0", None)]
#[case::m60("PT1H60M", 0, false, "+ 02:00:00.0", None)]
#[case::h24("P1DT24H", 0, false, "+ 2d", None)]
#[case::d32("P1M32D", 0, false, "+ 1m 32d", None)]
#[case::zero_inverted("PT0S", 0, true, "0s", Some("0s"))]
#[case::us_100_inverted("PT0S", 100_000, true, "- 00:00:00.100", Some("%is"))]
#[case::us_1200_inverted("PT0S", 1_200, true, "- 00:00:00.001200", Some("%is"))]
#[case::us_10_inverted("PT0S", 10, true, "- 00:00:00.000010", Some("%is"))]
#[case::s1_inverted("PT1S", 0, true, "- 00:00:01.0", Some("%is"))]
#[case::m2_inverted("PT2M", 0, true, "- 00:02:00.0", Some("%is"))]
#[case::h3_inverted("PT3H", 0, true, "- 03:00:00.0", Some("%ss"))]
#[case::d4_inverted("P4D", 0, true, "- 4d", Some("%ss"))]
#[case::mo5_inverted("P5M", 0, true, "- 5m", None)]
#[case::y6_inverted("P6Y", 0, true, "- 6y", None)]
#[case::all_inverted("P1Y2M3DT4H5M6S", 0, true, "- 1y 2m 3d 04:05:06.0", None)]
#[case::s60_inverted("PT1M60S", 0, true, "- 00:02:00.0", None)]
#[case::m60_inverted("PT1H60M", 0, true, "- 02:00:00.0", None)]
#[case::h24_inverted("P1DT24H", 0, true, "- 2d", None)]
#[case::d32_inverted("P1M32D", 0, true, "- 1m 32d", None)]
fn testDumpInterval(
    #[case] interval_spec: &str,
    #[case] ms: i64,
    #[case] invert: bool,
    #[case] expected: &str,
    #[case] _x_seconds: Option<&str>,
) {
    let interval = create_interval(interval_spec, ms, invert);

    let x_dump = format!("DateInterval {{\n  interval: {expected}\n%A}}");

    assert_dump_matches_format(&x_dump, &interval, 0);
}

#[rstest]
#[case::zero("PT0S", 0, false, "0s", Some("0s"))]
#[case::us_100("PT0S", 100_000, false, "+ 00:00:00.100", Some("%is"))]
#[case::us_1200("PT0S", 1_200, false, "+ 00:00:00.001200", Some("%is"))]
#[case::us_10("PT0S", 10, false, "+ 00:00:00.000010", Some("%is"))]
#[case::s1("PT1S", 0, false, "+ 00:00:01.0", Some("%is"))]
#[case::m2("PT2M", 0, false, "+ 00:02:00.0", Some("%is"))]
#[case::h3("PT3H", 0, false, "+ 03:00:00.0", Some("%ss"))]
#[case::d4("P4D", 0, false, "+ 4d", Some("%ss"))]
#[case::mo5("P5M", 0, false, "+ 5m", None)]
#[case::y6("P6Y", 0, false, "+ 6y", None)]
#[case::all("P1Y2M3DT4H5M6S", 0, false, "+ 1y 2m 3d 04:05:06.0", None)]
#[case::s60("PT1M60S", 0, false, "+ 00:02:00.0", None)]
#[case::m60("PT1H60M", 0, false, "+ 02:00:00.0", None)]
#[case::h24("P1DT24H", 0, false, "+ 2d", None)]
#[case::d32("P1M32D", 0, false, "+ 1m 32d", None)]
#[case::zero_inverted("PT0S", 0, true, "0s", Some("0s"))]
#[case::us_100_inverted("PT0S", 100_000, true, "- 00:00:00.100", Some("%is"))]
#[case::us_1200_inverted("PT0S", 1_200, true, "- 00:00:00.001200", Some("%is"))]
#[case::us_10_inverted("PT0S", 10, true, "- 00:00:00.000010", Some("%is"))]
#[case::s1_inverted("PT1S", 0, true, "- 00:00:01.0", Some("%is"))]
#[case::m2_inverted("PT2M", 0, true, "- 00:02:00.0", Some("%is"))]
#[case::h3_inverted("PT3H", 0, true, "- 03:00:00.0", Some("%ss"))]
#[case::d4_inverted("P4D", 0, true, "- 4d", Some("%ss"))]
#[case::mo5_inverted("P5M", 0, true, "- 5m", None)]
#[case::y6_inverted("P6Y", 0, true, "- 6y", None)]
#[case::all_inverted("P1Y2M3DT4H5M6S", 0, true, "- 1y 2m 3d 04:05:06.0", None)]
#[case::s60_inverted("PT1M60S", 0, true, "- 00:02:00.0", None)]
#[case::m60_inverted("PT1H60M", 0, true, "- 02:00:00.0", None)]
#[case::h24_inverted("P1DT24H", 0, true, "- 2d", None)]
#[case::d32_inverted("P1M32D", 0, true, "- 1m 32d", None)]
fn testDumpIntervalExcludingVerbosity(
    #[case] interval_spec: &str,
    #[case] ms: i64,
    #[case] invert: bool,
    #[case] expected: &str,
    #[case] _x_seconds: Option<&str>,
) {
    let interval = create_interval(interval_spec, ms, invert);

    let x_dump = format!("DateInterval {{\n  interval: {expected}\n}}");

    assert_dump_equals(&x_dump, &interval, Caster::EXCLUDE_VERBOSE);
}

#[rstest]
#[case::zero("PT0S", 0, false, "0s", Some("0s"))]
#[case::us_100("PT0S", 100_000, false, "+ 00:00:00.100", Some("%is"))]
#[case::us_1200("PT0S", 1_200, false, "+ 00:00:00.001200", Some("%is"))]
#[case::us_10("PT0S", 10, false, "+ 00:00:00.000010", Some("%is"))]
#[case::s1("PT1S", 0, false, "+ 00:00:01.0", Some("%is"))]
#[case::m2("PT2M", 0, false, "+ 00:02:00.0", Some("%is"))]
#[case::h3("PT3H", 0, false, "+ 03:00:00.0", Some("%ss"))]
#[case::d4("P4D", 0, false, "+ 4d", Some("%ss"))]
#[case::mo5("P5M", 0, false, "+ 5m", None)]
#[case::y6("P6Y", 0, false, "+ 6y", None)]
#[case::all("P1Y2M3DT4H5M6S", 0, false, "+ 1y 2m 3d 04:05:06.0", None)]
#[case::s60("PT1M60S", 0, false, "+ 00:02:00.0", None)]
#[case::m60("PT1H60M", 0, false, "+ 02:00:00.0", None)]
#[case::h24("P1DT24H", 0, false, "+ 2d", None)]
#[case::d32("P1M32D", 0, false, "+ 1m 32d", None)]
#[case::zero_inverted("PT0S", 0, true, "0s", Some("0s"))]
#[case::us_100_inverted("PT0S", 100_000, true, "- 00:00:00.100", Some("%is"))]
#[case::us_1200_inverted("PT0S", 1_200, true, "- 00:00:00.001200", Some("%is"))]
#[case::us_10_inverted("PT0S", 10, true, "- 00:00:00.000010", Some("%is"))]
#[case::s1_inverted("PT1S", 0, true, "- 00:00:01.0", Some("%is"))]
#[case::m2_inverted("PT2M", 0, true, "- 00:02:00.0", Some("%is"))]
#[case::h3_inverted("PT3H", 0, true, "- 03:00:00.0", Some("%ss"))]
#[case::d4_inverted("P4D", 0, true, "- 4d", Some("%ss"))]
#[case::mo5_inverted("P5M", 0, true, "- 5m", None)]
#[case::y6_inverted("P6Y", 0, true, "- 6y", None)]
#[case::all_inverted("P1Y2M3DT4H5M6S", 0, true, "- 1y 2m 3d 04:05:06.0", None)]
#[case::s60_inverted("PT1M60S", 0, true, "- 00:02:00.0", None)]
#[case::m60_inverted("PT1H60M", 0, true, "- 02:00:00.0", None)]
#[case::h24_inverted("P1DT24H", 0, true, "- 2d", None)]
#[case::d32_inverted("P1M32D", 0, true, "- 1m 32d", None)]
fn testCastInterval(
    #[case] interval_spec: &str,
    #[case] ms: i64,
    #[case] invert: bool,
    #[case] x_interval: &str,
    #[case] x_seconds: Option<&str>,
) {
    let interval = create_interval(interval_spec, ms, invert);
    let mut stub = Stub::new();

    let mut a = PhpArray::new();
    a.insert("foo", Value::from("bar"));
    let cast = date_caster::cast_interval(&interval, a, &mut stub, false, Caster::EXCLUDE_VERBOSE)
        .expect("castInterval()");

    let x_dump = format!("array:1 [\n  \"\\x00~\\x00interval\" => {x_interval}\n]");

    assert_dump_equals(&x_dump, &Value::Array(cast.clone()), 0);

    let Some(x_seconds) = x_seconds else {
        return;
    };

    assert_dump_matches_format(
        &const_stub_dump(x_interval, x_seconds),
        cast.get(&virtual_key("interval")).expect("interval"),
        0,
    );
}

/// `$xRegion` of `provideTimeZones()`.
const X_REGION: &str = if date_caster::INTL_LOADED { "%s" } else { "" };

#[rstest]
#[case::minus_12("-12:00", "-12:00", "")]
#[case::utc_offset("+00:00", "+00:00", "")]
#[case::plus_14("+14:00", "+14:00", "")]
#[case::gmt("GMT", "+00:00", "")]
#[case::a("a", "+01:00", "")]
#[case::b("b", "+02:00", "")]
#[case::z("z", "+00:00", "")]
#[case::tunis("Africa/Tunis", "Africa/Tunis (%s:00)", X_REGION)]
#[case::panama("America/Panama", "America/Panama (%s:00)", X_REGION)]
#[case::jerusalem("Asia/Jerusalem", "Asia/Jerusalem (%s:00)", X_REGION)]
#[case::canary("Atlantic/Canary", "Atlantic/Canary (%s:00)", X_REGION)]
#[case::perth("Australia/Perth", "Australia/Perth (%s:00)", X_REGION)]
#[case::zurich("Europe/Zurich", "Europe/Zurich (%s:00)", X_REGION)]
#[case::tahiti("Pacific/Tahiti", "Pacific/Tahiti (%s:00)", X_REGION)]
fn testDumpTimeZone(#[case] timezone: &str, #[case] expected: &str, #[case] _x_region: &str) {
    let timezone = Value::new_object(zone(timezone));

    let x_dump = format!("DateTimeZone {{\n  timezone: {expected}\n%A}}");

    assert_dump_matches_format(&x_dump, &timezone, 0);
}

#[rstest]
#[case::minus_12("-12:00", "-12:00", "")]
#[case::utc_offset("+00:00", "+00:00", "")]
#[case::plus_14("+14:00", "+14:00", "")]
#[case::gmt("GMT", "+00:00", "")]
#[case::a("a", "+01:00", "")]
#[case::b("b", "+02:00", "")]
#[case::z("z", "+00:00", "")]
#[case::tunis("Africa/Tunis", "Africa/Tunis (%s:00)", X_REGION)]
#[case::panama("America/Panama", "America/Panama (%s:00)", X_REGION)]
#[case::jerusalem("Asia/Jerusalem", "Asia/Jerusalem (%s:00)", X_REGION)]
#[case::canary("Atlantic/Canary", "Atlantic/Canary (%s:00)", X_REGION)]
#[case::perth("Australia/Perth", "Australia/Perth (%s:00)", X_REGION)]
#[case::zurich("Europe/Zurich", "Europe/Zurich (%s:00)", X_REGION)]
#[case::tahiti("Pacific/Tahiti", "Pacific/Tahiti (%s:00)", X_REGION)]
fn testDumpTimeZoneExcludingVerbosity(
    #[case] timezone: &str,
    #[case] expected: &str,
    #[case] _x_region: &str,
) {
    let timezone = Value::new_object(zone(timezone));

    let x_dump = format!("DateTimeZone {{\n  timezone: {expected}\n}}");

    assert_dump_matches_format(&x_dump, &timezone, Caster::EXCLUDE_VERBOSE);
}

#[rstest]
#[case::minus_12("-12:00", "-12:00", "")]
#[case::utc_offset("+00:00", "+00:00", "")]
#[case::plus_14("+14:00", "+14:00", "")]
#[case::gmt("GMT", "+00:00", "")]
#[case::a("a", "+01:00", "")]
#[case::b("b", "+02:00", "")]
#[case::z("z", "+00:00", "")]
#[case::tunis("Africa/Tunis", "Africa/Tunis (%s:00)", X_REGION)]
#[case::panama("America/Panama", "America/Panama (%s:00)", X_REGION)]
#[case::jerusalem("Asia/Jerusalem", "Asia/Jerusalem (%s:00)", X_REGION)]
#[case::canary("Atlantic/Canary", "Atlantic/Canary (%s:00)", X_REGION)]
#[case::perth("Australia/Perth", "Australia/Perth (%s:00)", X_REGION)]
#[case::zurich("Europe/Zurich", "Europe/Zurich (%s:00)", X_REGION)]
#[case::tahiti("Pacific/Tahiti", "Pacific/Tahiti (%s:00)", X_REGION)]
fn testCastTimeZone(#[case] timezone: &str, #[case] x_timezone: &str, #[case] x_region: &str) {
    let timezone = Value::new_object(zone(timezone));
    let mut stub = Stub::new();

    let mut a = PhpArray::new();
    a.insert("foo", Value::from("bar"));
    let cast = date_caster::cast_time_zone(&timezone, a, &mut stub, false, Caster::EXCLUDE_VERBOSE)
        .expect("castTimeZone()");

    let x_dump = format!("array:1 [\n  \"\\x00~\\x00timezone\" => {x_timezone}\n]");

    assert_dump_matches_format(&x_dump, &Value::Array(cast.clone()), 0);

    assert_dump_matches_format(
        &const_stub_dump(x_timezone, x_region),
        cast.get(&virtual_key("timezone")).expect("timezone"),
        0,
    );
}

/// The third argument of `providePeriods()`: an end date or a number of
/// recurrences.
enum End {
    Date(&'static str),
    Recurrences(i64),
}

fn period(start: &Value, interval: PeriodInterval, end: &PeriodEnd, options: i64) -> Value {
    Value::new_object(
        DatePeriod::new(start, interval, end, options)
            .expect("dates")
            .expect("new DatePeriod()"),
    )
}

fn iso(interval: &str) -> PeriodInterval {
    PeriodInterval::Iso(
        DateInterval::new(interval.as_bytes())
            .expect("supported")
            .expect("valid"),
    )
}

#[rstest]
#[case::end_2(
    "2017-01-01",
    "P1D",
    End::Date("2017-01-03"),
    0,
    "every + 1d, from [2017-01-01 00:00:00.0 to 2017-01-03 00:00:00.0[",
    "1) 2017-01-01%a2) 2017-01-02"
)]
#[case::rec_1(
    "2017-01-01",
    "P1D",
    End::Recurrences(1),
    0,
    "every + 1d, from [2017-01-01 00:00:00.0 recurring 2 time/s",
    "1) 2017-01-01%a2) 2017-01-02"
)]
#[case::end_3(
    "2017-01-01",
    "P1D",
    End::Date("2017-01-04"),
    0,
    "every + 1d, from [2017-01-01 00:00:00.0 to 2017-01-04 00:00:00.0[",
    "1) 2017-01-01%a2) 2017-01-02%a3) 2017-01-03"
)]
#[case::rec_2(
    "2017-01-01",
    "P1D",
    End::Recurrences(2),
    0,
    "every + 1d, from [2017-01-01 00:00:00.0 recurring 3 time/s",
    "1) 2017-01-01%a2) 2017-01-02%a3) 2017-01-03"
)]
#[case::end_4(
    "2017-01-01",
    "P1D",
    End::Date("2017-01-05"),
    0,
    "every + 1d, from [2017-01-01 00:00:00.0 to 2017-01-05 00:00:00.0[",
    "1) 2017-01-01%a2) 2017-01-02%a1 more"
)]
#[case::rec_3(
    "2017-01-01",
    "P1D",
    End::Recurrences(3),
    0,
    "every + 1d, from [2017-01-01 00:00:00.0 recurring 4 time/s",
    "1) 2017-01-01%a2) 2017-01-02%a3) 2017-01-03%a1 more"
)]
#[case::end_20(
    "2017-01-01",
    "P1D",
    End::Date("2017-01-21"),
    0,
    "every + 1d, from [2017-01-01 00:00:00.0 to 2017-01-21 00:00:00.0[",
    "1) 2017-01-01%a17 more"
)]
#[case::rec_19(
    "2017-01-01",
    "P1D",
    End::Recurrences(19),
    0,
    "every + 1d, from [2017-01-01 00:00:00.0 recurring 20 time/s",
    "1) 2017-01-01%a17 more"
)]
#[case::time_end(
    "2017-01-01 01:00:00",
    "P1D",
    End::Date("2017-01-03 01:00:00"),
    0,
    "every + 1d, from [2017-01-01 01:00:00.0 to 2017-01-03 01:00:00.0[",
    "1) 2017-01-01 01:00:00.0%a2) 2017-01-02 01:00:00.0"
)]
#[case::time_rec(
    "2017-01-01 01:00:00",
    "P1D",
    End::Recurrences(1),
    0,
    "every + 1d, from [2017-01-01 01:00:00.0 recurring 2 time/s",
    "1) 2017-01-01 01:00:00.0%a2) 2017-01-02 01:00:00.0"
)]
#[case::dt1h_end(
    "2017-01-01",
    "P1DT1H",
    End::Date("2017-01-03"),
    0,
    "every + 1d 01:00:00.0, from [2017-01-01 00:00:00.0 to 2017-01-03 00:00:00.0[",
    "1) 2017-01-01 00:00:00.0%a2) 2017-01-02 01:00:00.0"
)]
#[case::dt1h_rec(
    "2017-01-01",
    "P1DT1H",
    End::Recurrences(1),
    0,
    "every + 1d 01:00:00.0, from [2017-01-01 00:00:00.0 recurring 2 time/s",
    "1) 2017-01-01 00:00:00.0%a2) 2017-01-02 01:00:00.0"
)]
#[case::exclude_end(
    "2017-01-01",
    "P1D",
    End::Date("2017-01-04"),
    DatePeriod::EXCLUDE_START_DATE,
    "every + 1d, from ]2017-01-01 00:00:00.0 to 2017-01-04 00:00:00.0[",
    "1) 2017-01-02%a2) 2017-01-03"
)]
#[case::exclude_rec(
    "2017-01-01",
    "P1D",
    End::Recurrences(2),
    DatePeriod::EXCLUDE_START_DATE,
    "every + 1d, from ]2017-01-01 00:00:00.0 recurring 2 time/s",
    "1) 2017-01-02%a2) 2017-01-03"
)]
#[case::zero(
    "2017-01-01",
    "PT0S",
    End::Date("2017-01-05"),
    0,
    "every 0s, from [2017-01-01 00:00:00.0 to 2017-01-05 00:00:00.0[",
    "1) 2017-01-01%a2) 2017-01-01%a3) 2017-01-01"
)]
fn testDumpPeriod(
    #[case] start: &str,
    #[case] interval: &str,
    #[case] end: End,
    #[case] options: i64,
    #[case] expected: &str,
    #[case] _x_dates: &str,
) {
    let default = date_default_timezone_get();
    let end = match end {
        End::Date(end) => PeriodEnd::Date(DateTime::object(
            DateTimeImmutable::new(end, Some(&default)).expect(end),
        )),
        End::Recurrences(n) => PeriodEnd::Recurrences(n),
    };
    let p = period(
        &Value::new_object(DateTimeImmutable::new(start, Some(&default)).expect(start)),
        iso(interval),
        &end,
        options,
    );

    let x_dump = format!("DatePeriod {{\n  period: {expected}\n%A}}");

    assert_dump_matches_format(&x_dump, &p, 0);
}

#[rstest]
#[case::end_2(
    "2017-01-01",
    "P1D",
    End::Date("2017-01-03"),
    0,
    "every + 1d, from [2017-01-01 00:00:00.0 to 2017-01-03 00:00:00.0[",
    "1) 2017-01-01%a2) 2017-01-02"
)]
#[case::rec_1(
    "2017-01-01",
    "P1D",
    End::Recurrences(1),
    0,
    "every + 1d, from [2017-01-01 00:00:00.0 recurring 2 time/s",
    "1) 2017-01-01%a2) 2017-01-02"
)]
#[case::end_3(
    "2017-01-01",
    "P1D",
    End::Date("2017-01-04"),
    0,
    "every + 1d, from [2017-01-01 00:00:00.0 to 2017-01-04 00:00:00.0[",
    "1) 2017-01-01%a2) 2017-01-02%a3) 2017-01-03"
)]
#[case::rec_2(
    "2017-01-01",
    "P1D",
    End::Recurrences(2),
    0,
    "every + 1d, from [2017-01-01 00:00:00.0 recurring 3 time/s",
    "1) 2017-01-01%a2) 2017-01-02%a3) 2017-01-03"
)]
#[case::end_4(
    "2017-01-01",
    "P1D",
    End::Date("2017-01-05"),
    0,
    "every + 1d, from [2017-01-01 00:00:00.0 to 2017-01-05 00:00:00.0[",
    "1) 2017-01-01%a2) 2017-01-02%a1 more"
)]
#[case::rec_3(
    "2017-01-01",
    "P1D",
    End::Recurrences(3),
    0,
    "every + 1d, from [2017-01-01 00:00:00.0 recurring 4 time/s",
    "1) 2017-01-01%a2) 2017-01-02%a3) 2017-01-03%a1 more"
)]
#[case::end_20(
    "2017-01-01",
    "P1D",
    End::Date("2017-01-21"),
    0,
    "every + 1d, from [2017-01-01 00:00:00.0 to 2017-01-21 00:00:00.0[",
    "1) 2017-01-01%a17 more"
)]
#[case::rec_19(
    "2017-01-01",
    "P1D",
    End::Recurrences(19),
    0,
    "every + 1d, from [2017-01-01 00:00:00.0 recurring 20 time/s",
    "1) 2017-01-01%a17 more"
)]
#[case::time_end(
    "2017-01-01 01:00:00",
    "P1D",
    End::Date("2017-01-03 01:00:00"),
    0,
    "every + 1d, from [2017-01-01 01:00:00.0 to 2017-01-03 01:00:00.0[",
    "1) 2017-01-01 01:00:00.0%a2) 2017-01-02 01:00:00.0"
)]
#[case::time_rec(
    "2017-01-01 01:00:00",
    "P1D",
    End::Recurrences(1),
    0,
    "every + 1d, from [2017-01-01 01:00:00.0 recurring 2 time/s",
    "1) 2017-01-01 01:00:00.0%a2) 2017-01-02 01:00:00.0"
)]
#[case::dt1h_end(
    "2017-01-01",
    "P1DT1H",
    End::Date("2017-01-03"),
    0,
    "every + 1d 01:00:00.0, from [2017-01-01 00:00:00.0 to 2017-01-03 00:00:00.0[",
    "1) 2017-01-01 00:00:00.0%a2) 2017-01-02 01:00:00.0"
)]
#[case::dt1h_rec(
    "2017-01-01",
    "P1DT1H",
    End::Recurrences(1),
    0,
    "every + 1d 01:00:00.0, from [2017-01-01 00:00:00.0 recurring 2 time/s",
    "1) 2017-01-01 00:00:00.0%a2) 2017-01-02 01:00:00.0"
)]
#[case::exclude_end(
    "2017-01-01",
    "P1D",
    End::Date("2017-01-04"),
    DatePeriod::EXCLUDE_START_DATE,
    "every + 1d, from ]2017-01-01 00:00:00.0 to 2017-01-04 00:00:00.0[",
    "1) 2017-01-02%a2) 2017-01-03"
)]
#[case::exclude_rec(
    "2017-01-01",
    "P1D",
    End::Recurrences(2),
    DatePeriod::EXCLUDE_START_DATE,
    "every + 1d, from ]2017-01-01 00:00:00.0 recurring 2 time/s",
    "1) 2017-01-02%a2) 2017-01-03"
)]
#[case::zero(
    "2017-01-01",
    "PT0S",
    End::Date("2017-01-05"),
    0,
    "every 0s, from [2017-01-01 00:00:00.0 to 2017-01-05 00:00:00.0[",
    "1) 2017-01-01%a2) 2017-01-01%a3) 2017-01-01"
)]
fn testCastPeriod(
    #[case] start: &str,
    #[case] interval: &str,
    #[case] end: End,
    #[case] options: i64,
    #[case] x_period: &str,
    #[case] x_dates: &str,
) {
    let end = match end {
        End::Date(end) => PeriodEnd::Date(Value::new_object(immutable(end, "UTC"))),
        End::Recurrences(n) => PeriodEnd::Recurrences(n),
    };
    let p = period(
        &Value::new_object(immutable(start, "UTC")),
        iso(interval),
        &end,
        options,
    );
    let mut stub = Stub::new();

    let cast =
        date_caster::cast_period(&p, PhpArray::new(), &mut stub, false, 0).expect("castPeriod()");

    let x_dump = format!("array:1 [\n  \"\\x00~\\x00period\" => {x_period}\n]");

    assert_dump_equals(&x_dump, &Value::Array(cast.clone()), 0);

    assert_dump_matches_format(
        &const_stub_dump(x_period, &format!("%A{x_dates}%A")),
        cast.get(&virtual_key("period")).expect("period"),
        0,
    );
}

/// `$cast["\0~\0period"]->value`.
fn period_value(cast: &PhpArray) -> Value {
    let stub = StubObject::from_value(cast.get(&virtual_key("period")).expect("period"))
        .expect("a ConstStub");
    stub.get().value
}

const SAME_DATE: &str =
    "1) 2017-01-01 00:00:00.0\n2) 2017-01-01 00:00:00.0\n3) 2017-01-01 00:00:00.0";

#[rstest]
#[case::zero_seconds(iso("PT0S"), SAME_DATE)]
#[case::zero_days(iso("P0D"), SAME_DATE)]
#[case::day_ago(
    PeriodInterval::Relative(RelativeInterval::create_from_date_string("1 day ago").expect("1 day ago")),
    "1) 2017-01-01 00:00:00.0\n2) 2016-12-31 00:00:00.0\n3) 2016-12-30 00:00:00.0"
)]
fn testCastPeriodWithNonForwardInterval(#[case] interval: PeriodInterval, #[case] x_dates: &str) {
    let p = period(
        &Value::new_object(immutable("2017-01-01", "UTC")),
        interval,
        &PeriodEnd::Date(Value::new_object(immutable("2018-01-01", "UTC"))),
        0,
    );
    let mut stub = Stub::new();

    let cast =
        date_caster::cast_period(&p, PhpArray::new(), &mut stub, false, 0).expect("castPeriod()");

    assert!(period_value(&cast).identical(&Value::from(x_dates)));
}

#[test]
fn testCastPeriodWithSubSecondInterval() {
    let p = period(
        &Value::new_object(immutable("2017-01-01", "UTC")),
        PeriodInterval::Relative(
            RelativeInterval::create_from_date_string("500 milliseconds").expect("interval"),
        ),
        &PeriodEnd::Date(Value::new_object(immutable("2017-01-02", "UTC"))),
        0,
    );
    let mut stub = Stub::new();

    let cast =
        date_caster::cast_period(&p, PhpArray::new(), &mut stub, false, 0).expect("castPeriod()");

    assert!(period_value(&cast).identical(&Value::from(
        "1) 2017-01-01 00:00:00.0\n2) 2017-01-01 00:00:00.500\n3) 2017-01-01 00:00:01.0\n172797 more"
    )));
}
