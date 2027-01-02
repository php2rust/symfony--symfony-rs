//! DatePointTest.php at symfony/clock
//! 7e6b34563da2870b8041066a12f21e2f69101458. Names and assertions are
//! PHPUnit's; `#[TestWith]` rows and data provider cases run in a loop
//! inside the test. Each test takes `ClockSensitiveTrait::before_test()`,
//! the port of the trait's `#[Before]`/`#[After]` hooks.
//! `assertInstanceOf(DatePoint::class, ...)` holds by type.
//!
//! Upstream: symfony/clock Tests/DatePointTest.php

use std::sync::Arc;

use php2rs_rustfony_clock::php::{DateError, DateTimeImmutable, DateTimeZone, Timestamp};
use php2rs_rustfony_clock::test::ClockSensitiveTrait;
use php2rs_rustfony_clock::{Clock, DatePoint, NativeClock};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn testDatePoint() -> TestResult {
    let _clock = ClockSensitiveTrait::before_test();
    ClockSensitiveTrait::mock_time("2010-01-28 15:00:00 UTC")?;

    let date = DatePoint::new("now", None, None)?;
    assert_eq!("2010-01-28 15:00:00 UTC", date.format("Y-m-d H:i:s e"));

    let date = DatePoint::new("+1 day Europe/Paris", None, None)?;
    assert_eq!(
        "2010-01-29 16:00:00 Europe/Paris",
        date.format("Y-m-d H:i:s e")
    );

    let date = DatePoint::new("2022-01-28 15:00:00 Europe/Paris", None, None)?;
    assert_eq!(
        "2022-01-28 15:00:00 Europe/Paris",
        date.format("Y-m-d H:i:s e")
    );
    Ok(())
}

fn provideDatetimeStrings() -> [&'static str; 20] {
    [
        "now",
        "+1 day",
        "+90 minutes",
        "2024-01-01",
        "2024-01-01 10:00",
        "2024-03-31 02:30",
        "10:00",
        "tomorrow",
        "midnight",
        "noon",
        "yesterday 14:00",
        "first day of next month",
        "last monday",
        "2024-01-01 10:00 Europe/Paris",
        "now Asia/Tokyo",
        "+1 day Asia/Tokyo",
        "10:00 Asia/Tokyo",
        "+1 hour +05:00",
        "2024-01-01T10:00:00+05:00",
        "@1700000000",
    ]
}

#[test]
fn testNativeClockGivesSameResultAsReferenceDate() -> TestResult {
    let _clock = ClockSensitiveTrait::before_test();
    Clock::set(Arc::new(NativeClock::new(Some("Europe/Madrid".into()))?));
    for timezone in [None, Some("America/New_York")] {
        let timezone = timezone.map(DateTimeZone::new).transpose()?;
        for datetime in provideDatetimeStrings() {
            let with_reference = || -> Result<DatePoint, DateError> {
                let reference =
                    DateTimeImmutable::new("now", Some(&DateTimeZone::new("Europe/Madrid")?))?;
                DatePoint::new(datetime, timezone.as_ref(), Some(&reference))
            };
            let before = with_reference()?;
            let date = DatePoint::new(datetime, timezone.as_ref(), None)?;
            let after = with_reference()?;

            assert_eq!(
                before.get_timezone().get_name(),
                date.get_timezone().get_name(),
                "{datetime}"
            );
            assert!(before <= date && date <= after, "{datetime}");
        }
    }
    Ok(())
}

#[test]
fn testNativeClockGivesSameResultAsReferenceDateInFallBackHour() -> TestResult {
    let _clock = ClockSensitiveTrait::before_test();
    Clock::set(Arc::new(NativeClock::new(None)?));
    for (timezone, day, time) in [
        ("Europe/Paris", "2016-10-30", "02:30"),
        ("Australia/Sydney", "2016-04-03", "02:30"),
        ("America/New_York", "2016-11-06", "01:30"),
    ] {
        let timezone = DateTimeZone::new(timezone)?;

        // a date relative to today that falls in the repeated hour of a past fall-back day
        let today = DateTimeImmutable::new("today", Some(&timezone))?;
        let days = days_between(day, &today.format("Y-m-d"))?;
        let datetime = format!("-{days} days {time}");

        let now = DateTimeImmutable::new("now", Some(&timezone))?;
        let expected = DatePoint::new(&datetime, Some(&timezone), Some(&now))?;

        assert_eq!(
            expected.format("Y-m-d H:i:sP"),
            DatePoint::new(&datetime, Some(&timezone), None)?.format("Y-m-d H:i:sP")
        );
    }
    Ok(())
}

/// `$from->diff($to)->days` of two dates.
fn days_between(from: &str, to: &str) -> Result<i64, DateError> {
    let utc = DateTimeZone::new("UTC")?;
    let from = DateTimeImmutable::new(from, Some(&utc))?;
    let to = DateTimeImmutable::new(to, Some(&utc))?;
    Ok((to.get_timestamp() - from.get_timestamp()) / 86400)
}

#[test]
fn testFallBackHourWithTimezoneThatCannotBeParsedInString() -> TestResult {
    let _clock = ClockSensitiveTrait::before_test();
    for reference in ["2016-11-06 05:30:00 UTC", "2016-11-06 06:30:00 UTC"] {
        let reference = DateTimeImmutable::new(reference, None)?;
        let date = DatePoint::new(
            "now",
            Some(&DateTimeZone::new("US/Eastern")?),
            Some(&reference),
        )?;

        assert_eq!(
            "2016-11-06 01:30:00 US/Eastern",
            date.format("Y-m-d H:i:s e")
        );
    }
    Ok(())
}

#[test]
fn testEmptyStringIsRejectedWithNativeClock() -> TestResult {
    let _clock = ClockSensitiveTrait::before_test();
    Clock::set(Arc::new(NativeClock::new(None)?));

    let error = DatePoint::new("", None, None).unwrap_err();
    assert!(matches!(error, DateError::MalformedString(_)));
    Ok(())
}

#[test]
fn testUsesTimezoneOfGlobalNativeClock() -> TestResult {
    let _clock = ClockSensitiveTrait::before_test();
    Clock::set(Arc::new(NativeClock::new(Some("Asia/Tokyo".into()))?));

    for (expected, datetime, timezone) in [
        ("Asia/Tokyo", "now", None),
        ("Asia/Tokyo", "+1 day", None),
        ("UTC", "now", Some(DateTimeZone::new("UTC")?)),
    ] {
        let date = DatePoint::new(datetime, timezone.as_ref(), None)?;
        assert_eq!(expected, date.get_timezone().get_name());
    }
    Ok(())
}

#[test]
fn testNowWithNativeClock() -> TestResult {
    let _clock = ClockSensitiveTrait::before_test();
    Clock::set(Arc::new(NativeClock::new(Some("Asia/Tokyo".into()))?));

    let before = DateTimeImmutable::now();
    let date = DatePoint::new("now", None, None)?;
    let after = DateTimeImmutable::now();

    assert_eq!("Asia/Tokyo", date.get_timezone().get_name());
    assert!(*date >= before);
    assert!(*date <= after);

    assert_eq!(
        "UTC",
        DatePoint::new("now", Some(&DateTimeZone::new("UTC")?), None)?
            .get_timezone()
            .get_name()
    );
    Ok(())
}

#[test]
fn testFallBackHourWithReference() -> TestResult {
    let _clock = ClockSensitiveTrait::before_test();
    for (expected, datetime, reference) in [
        (
            "2016-10-30 02:30:00+02:00",
            "now",
            "2016-10-30 00:30:00 UTC",
        ),
        (
            "2016-10-30 02:30:01+02:00",
            "+1 second",
            "2016-10-30 00:30:00 UTC",
        ),
        (
            "2016-10-30 02:30:00+01:00",
            "now",
            "2016-10-30 01:30:00 UTC",
        ),
        (
            "2016-10-30 02:30:01+01:00",
            "+1 second",
            "2016-10-30 01:30:00 UTC",
        ),
        (
            "2016-10-30 02:30:00+01:00",
            "2016-10-30 02:30",
            "2016-07-14 12:00:00 UTC",
        ),
        (
            "2016-10-30 02:30:00+02:00",
            "2016-10-30 02:30 Europe/Paris",
            "2016-01-14 12:00:00 UTC",
        ),
        (
            "2016-11-06 01:30:00-04:00",
            "now",
            "2016-11-06 05:30:00 UTC",
        ),
        (
            "2016-11-06 01:30:01-04:00",
            "+1 second",
            "2016-11-06 05:30:00 UTC",
        ),
        (
            "2016-11-06 01:30:00-05:00",
            "now",
            "2016-11-06 06:30:00 UTC",
        ),
        (
            "2016-11-06 01:30:01-05:00",
            "+1 second",
            "2016-11-06 06:30:00 UTC",
        ),
    ] {
        let timezone = DateTimeZone::new(if reference.contains("-11-06") {
            "America/New_York"
        } else {
            "Europe/Paris"
        })?;

        let reference = DateTimeImmutable::new(reference, None)?;
        let date = DatePoint::new(datetime, Some(&timezone), Some(&reference))?;
        assert_eq!(expected, date.format("Y-m-d H:i:sP"));

        ClockSensitiveTrait::mock_time(reference)?;

        let date = DatePoint::new(datetime, Some(&timezone), None)?;
        assert_eq!(expected, date.format("Y-m-d H:i:sP"));
    }
    Ok(())
}

#[test]
fn testCreateFromFormat() -> TestResult {
    let _clock = ClockSensitiveTrait::before_test();
    let date = DatePoint::create_from_format("Y-m-d H:i:s", "2010-01-28 15:00:00", None)?;

    assert_eq!("2010-01-28 15:00:00", date.format("Y-m-d H:i:s"));

    let error = DatePoint::create_from_format("Y-m-d H:i:s", "Bad Date", None).unwrap_err();
    assert!(matches!(error, DateError::MalformedString(_)));
    assert!(
        error
            .message()
            .contains("A four digit year could not be found")
    );
    Ok(())
}

fn provideValidTimestamps() -> Vec<(&'static str, Timestamp, &'static str)> {
    vec![
        (
            "positive integer",
            Timestamp::Int(1_359_188_516),
            "2013-01-26T08:21:56.000000+00:00",
        ),
        (
            "positive float",
            Timestamp::Float(1_359_188_516.123_456),
            "2013-01-26T08:21:56.123456+00:00",
        ),
        (
            "positive integer-ish float",
            Timestamp::Float(1_359_188_516.0),
            "2013-01-26T08:21:56.000000+00:00",
        ),
        (
            "zero as integer",
            Timestamp::Int(0),
            "1970-01-01T00:00:00.000000+00:00",
        ),
        (
            "zero as float",
            Timestamp::Float(0.0),
            "1970-01-01T00:00:00.000000+00:00",
        ),
        (
            "negative integer",
            Timestamp::Int(-100),
            "1969-12-31T23:58:20.000000+00:00",
        ),
        (
            "negative float",
            Timestamp::Float(-100.123_456),
            "1969-12-31T23:58:19.876544+00:00",
        ),
        (
            "negative integer-ish float",
            Timestamp::Float(-100.0),
            "1969-12-31T23:58:20.000000+00:00",
        ),
    ]
}

#[test]
fn testCreateFromTimestamp() -> TestResult {
    let _clock = ClockSensitiveTrait::before_test();
    for (name, timestamp, expected) in provideValidTimestamps() {
        let date = DatePoint::create_from_timestamp(timestamp)?;

        assert_eq!(expected, date.format("Y-m-d\\TH:i:s.uP"), "{name}");
    }
    Ok(())
}

fn provideOutOfRangeFloatTimestamps() -> [(&'static str, f64); 4] {
    [
        ("too large (positive)", 1e20),
        ("too large (negative)", -1e20),
        ("NaN", f64::NAN),
        ("infinity", f64::INFINITY),
    ]
}

#[test]
fn testCreateFromTimestampWithFloatOutOfRange() {
    let _clock = ClockSensitiveTrait::before_test();
    for (name, timestamp) in provideOutOfRangeFloatTimestamps() {
        let error = DatePoint::create_from_timestamp(timestamp).unwrap_err();
        assert!(matches!(error, DateError::Range(_)), "{name}");
        assert!(
            error.message().contains(
                "DateTimeImmutable::createFromTimestamp(): Argument #1 ($timestamp) must be a finite number between"
            ),
            "{name}"
        );
    }
}

#[test]
fn testModify() -> TestResult {
    let _clock = ClockSensitiveTrait::before_test();
    let date = DatePoint::new("2010-01-28 15:00:00", None, None)?;
    let date = date.modify("+1 day")?;

    assert_eq!("2010-01-29 15:00:00", date.format("Y-m-d H:i:s"));

    let error = date.modify("Bad Date").unwrap_err();
    assert!(matches!(error, DateError::MalformedString(_)));
    assert!(
        error
            .message()
            .contains("Failed to parse time string (Bad Date)")
    );
    Ok(())
}

#[test]
fn testMicrosecond() -> TestResult {
    let _clock = ClockSensitiveTrait::before_test();
    let date = DatePoint::new("2010-01-28 15:00:00.123456", None, None)?;

    assert_eq!("2010-01-28 15:00:00.123456", date.format("Y-m-d H:i:s.u"));

    let date = date.set_microsecond(789)?;

    assert_eq!("2010-01-28 15:00:00.000789", date.format("Y-m-d H:i:s.u"));
    assert_eq!(789, date.get_microsecond());

    let error = date.set_microsecond(1_000_000).unwrap_err();
    assert!(matches!(error, DateError::Range(_)));
    assert!(error.message().contains(
        "DatePoint::setMicrosecond(): Argument #1 ($microsecond) must be between 0 and 999999, 1000000 given"
    ));
    Ok(())
}

#[test]
fn testTimeDefaultsToMidnight() -> TestResult {
    let _clock = ClockSensitiveTrait::before_test();
    for (expected, datetime) in [
        ("2024-04-01 00:00:00.000000", "2024-04"),
        ("2024-04-09 00:00:00.000000", "2024-04-09"),
        ("2024-04-09 03:00:00.000000", "2024-04-09 03:00"),
        ("2024-04-09 00:00:00.123456", "2024-04-09 00:00:00.123456"),
    ] {
        let date = DateTimeImmutable::new(datetime, None)?;
        assert_eq!(expected, date.format("Y-m-d H:i:s.u"));

        let date = DatePoint::new(datetime, None, None)?;
        assert_eq!(expected, date.format("Y-m-d H:i:s.u"));
    }
    Ok(())
}

#[test]
fn testTimeDefaultsToMidnightWithReference() -> TestResult {
    let _clock = ClockSensitiveTrait::before_test();
    for (expected, datetime, timezone) in [
        ("2016-09-08 01:00:00.000000", "2016-09-08 +1 hour", "UTC"),
        ("2016-09-07 23:00:00.000000", "2016-09-08 -1 hour", "UTC"),
        ("2016-09-09 12:00:00.000000", "2016-09-08 +36 hours", "UTC"),
        ("2016-09-08 01:00:00.000000", "+1 hour 2016-09-08", "UTC"),
        ("2016-09-01 01:00:00.000000", "2016-09 +1 hour", "UTC"),
        (
            "2018-11-04 01:00:00.000000",
            "2018-11-04",
            "America/Sao_Paulo",
        ),
        ("2016-09-08 10:30:00.000000", "2016-09-08T1030", "UTC"),
        (
            "2016-09-09 10:30:00.000000",
            "2016-09-08 t1030 +1 day",
            "UTC",
        ),
    ] {
        let timezone = DateTimeZone::new(timezone)?;

        let date = DateTimeImmutable::new(datetime, Some(&timezone))?;
        assert_eq!(expected, date.format("Y-m-d H:i:s.u"));

        let reference = DateTimeImmutable::new("2024-01-10 22:20:02.654321", Some(&timezone))?;
        let date = DatePoint::new(datetime, Some(&timezone), Some(&reference))?;
        assert_eq!(expected, date.format("Y-m-d H:i:s.u"));
    }
    Ok(())
}

#[test]
fn testDatesOutsideThe32BitTimestampRange() -> TestResult {
    let _clock = ClockSensitiveTrait::before_test();
    for (expected, datetime, reference) in [
        ("3000-01-01 00:00:00.000000", "3000-01-01", None),
        ("1800-01-01 00:00:00.000000", "1800-01-01", None),
        (
            "3000-01-01 10:00:00.000000",
            "10:00",
            Some("3000-01-01 05:06:07.123456"),
        ),
        (
            "3000-01-01 10:30:00.000000",
            "t1030",
            Some("3000-01-01 05:06:07.123456"),
        ),
        (
            "1800-01-01 10:30:00.000000",
            "t1030",
            Some("1800-01-01 05:06:07.123456"),
        ),
        (
            "3000-01-02 05:06:07.123456",
            "+1 day",
            Some("3000-01-01 05:06:07.123456"),
        ),
    ] {
        let timezone = DateTimeZone::new("UTC")?;
        let reference = reference
            .map(|r| DateTimeImmutable::new(r, Some(&timezone)))
            .transpose()?;
        let date = DatePoint::new(datetime, Some(&timezone), reference.as_ref())?;

        assert_eq!(expected, date.format("Y-m-d H:i:s.u"));
    }
    Ok(())
}

#[test]
fn testDatesOutsideThe32BitTimestampRangeWithNativeClock() -> TestResult {
    let _clock = ClockSensitiveTrait::before_test();
    Clock::set(Arc::new(NativeClock::new(Some("UTC".into()))?));
    for (expected, datetime) in [
        ("3000-01-01 00:00:00.000000", "3000-01-01"),
        ("1800-01-01 00:00:00.000000", "1800-01-01"),
    ] {
        assert_eq!(
            expected,
            DatePoint::new(datetime, None, None)?.format("Y-m-d H:i:s.u")
        );
    }
    Ok(())
}
