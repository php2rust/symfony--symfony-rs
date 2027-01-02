//! Port of Tests/Trigger/PeriodicalTriggerTest.php.
//!
//! Upstream: symfony/scheduler Tests/Trigger/PeriodicalTriggerTest.php

use php2rs_compatibility_tools::date::{DateTimeImmutable, RelativeInterval};
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_rustfony_scheduler::exception::Class;
use php2rs_rustfony_scheduler::trigger::{
    DateInput, Frequency, PeriodicalTrigger, TriggerInterface,
};
use rstest::rstest;
use symfony_clock::Clock;
use symfony_clock::php::date_default_timezone_get;
use symfony_clock::test::ClockSensitiveTrait;

use crate::support::{date, date_in};

fn interval(spec: &str) -> DateInterval {
    DateInterval::new(spec.as_bytes()).unwrap().unwrap()
}

fn trigger(
    interval: impl Into<Frequency>,
    from: impl Into<DateInput>,
    until: impl Into<DateInput>,
) -> PeriodicalTrigger {
    PeriodicalTrigger::new(interval, Some(from.into()), Some(until.into())).unwrap()
}

/// `provideForConstructor()`: the trigger and whether it is optimizable.
fn constructor_case(case: usize) -> (PeriodicalTrigger, bool) {
    let now = "2022-02-22 13:34:00+01:00";
    let far_future = "3000-01-01";
    let from = date(now);
    let until = date(far_future);
    let t = |i: Frequency| trigger(i, &from, &until);
    match case {
        0 => (t(86400.into()), true),
        1 => (t("86400".into()), true),
        2 => (t("1 day".into()), false),
        3 => (t("24 hours".into()), true),
        4 => (t("1440 minutes".into()), true),
        5 => (t("86400 seconds".into()), true),
        6 => (t("1day".into()), false),
        7 => (t("24hours".into()), true),
        8 => (t("1440minutes".into()), true),
        9 => (t("86400seconds".into()), true),
        16 => (t("23 hours 59 minutes 60 seconds".into()), true),
        10 => (t("P1D".into()), false),
        11 => (t("PT24H".into()), true),
        12 => (t("PT1440M".into()), true),
        13 => (t("PT86400S".into()), true),
        14 => (trigger(interval("P1D"), now, far_future), false),
        _ => (
            PeriodicalTrigger::new(interval("P1D"), Some(now.into()), None).unwrap(),
            false,
        ),
    }
}

#[rstest]
fn testConstructor(
    #[values(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16)] case: usize,
) {
    let (trigger, optimizable) = constructor_case(case);
    let run = date("2922-02-22 12:34:00+00:00");

    assert_eq!(
        "2922-02-23 13:34:00+01:00",
        trigger
            .get_next_run_date(&run)
            .unwrap()
            .unwrap()
            .format("Y-m-d H:i:sP")
    );

    // test that we are using the fast algorithm for short period of time
    assert_eq!(optimizable, 0.0 != trigger.interval_in_seconds());
}

#[test]
fn testMultiUnitIntervalDoesNotDriftAcrossDstChange() {
    let from = date_in("2026-10-25 00:00:00", "Europe/Paris");
    let trigger = PeriodicalTrigger::new("1 hour 30 minutes", Some((&from).into()), None).unwrap();

    let run = trigger.get_next_run_date(&from).unwrap().unwrap();
    assert_eq!("2026-10-25 01:30:00+02:00", run.format("Y-m-d H:i:sP"));

    let run = trigger.get_next_run_date(&run).unwrap().unwrap();
    assert_eq!("2026-10-25 02:00:00+01:00", run.format("Y-m-d H:i:sP"));
}

#[test]
fn testIsoIntervalWithDaysOrMonthsFollowsTheCalendar() {
    let from = date_in("2026-03-28 09:00:00", "Europe/Paris");
    let trigger = PeriodicalTrigger::new("P1D", Some((&from).into()), None).unwrap();
    assert_eq!(
        "2026-03-29 09:00:00+02:00",
        trigger
            .get_next_run_date(&from)
            .unwrap()
            .unwrap()
            .format("Y-m-d H:i:sP")
    );

    let from = date_in("2026-02-01 09:00:00", "Europe/Paris");
    let trigger = PeriodicalTrigger::new("P1M", Some((&from).into()), None).unwrap();
    assert_eq!(
        "2026-03-01 09:00:00+01:00",
        trigger
            .get_next_run_date(&from)
            .unwrap()
            .unwrap()
            .format("Y-m-d H:i:sP")
    );
}

const GREATER_THAN_ZERO: &str = "The \"$interval\" argument must be greater than zero.";

#[rstest]
#[case::data_set_0(
    Frequency::from("wrong"),
    "Unknown or bad format (wrong) at position 0 (w): The timezone could not be found in the database"
)]
#[case::data_set_1(
    Frequency::from("3600.5"),
    "Unknown or bad format (3600.5) at position 5 (5): Unexpected character"
)]
#[case::data_set_2(
    Frequency::from("-3600"),
    "Unknown or bad format (-3600) at position 3 (0): Unexpected character"
)]
#[case::data_set_3(Frequency::from(-3600), GREATER_THAN_ZERO)]
#[case::data_set_4(Frequency::from("0"), GREATER_THAN_ZERO)]
#[case::data_set_5(Frequency::from(0), GREATER_THAN_ZERO)]
#[case::data_set_6(Frequency::from(f64::NAN), GREATER_THAN_ZERO)]
#[case::data_set_7(Frequency::from(f64::INFINITY), GREATER_THAN_ZERO)]
#[case::data_set_8(Frequency::from("PT0S"), GREATER_THAN_ZERO)]
#[case::data_set_9(Frequency::from("P0D"), GREATER_THAN_ZERO)]
#[case::data_set_10(Frequency::from("0 seconds"), GREATER_THAN_ZERO)]
#[case::data_set_11(Frequency::from(interval("PT0S")), GREATER_THAN_ZERO)]
fn testInvalidInterval(#[case] interval: Frequency, #[case] expected_message: &str) {
    let now = DateTimeImmutable::now();
    let until = now.modify("1 day").unwrap();
    let error = PeriodicalTrigger::new(interval, Some(now.into()), Some(until.into())).unwrap_err();

    assert_eq!(error.class(), &Class::InvalidArgument);
    assert!(
        error.message().contains(expected_message),
        "{}",
        error.message()
    );
}

#[rstest]
#[case::data_set_0("every 20 seconds", Frequency::from(20))]
#[case::data_set_1("every 20 seconds", Frequency::from("20"))]
#[case::data_set_2("every 2 seconds (PT2S)", Frequency::from("PT2S"))]
#[case::data_set_3("every P1D", Frequency::from("P1D"))]
#[case::data_set_4("every 20 seconds", Frequency::from("20 seconds"))]
#[case::data_set_5("every 4 minutes 20 seconds", Frequency::from("4 minutes 20 seconds"))]
#[case::data_set_6("every 2 hours", Frequency::from("2 hours"))]
#[case::data_set_7("every 2 seconds", Frequency::from(interval("PT2S")))]
#[case::data_set_8("DateInterval", Frequency::from(interval("P1D")))]
#[case::data_set_9(
    "last day of next month",
    Frequency::from(RelativeInterval::create_from_date_string("last day of next month").unwrap())
)]
fn testToString(#[case] expected: &str, #[case] interval: Frequency) {
    let trigger = trigger(
        interval,
        date("2022-02-22 13:34:00+00:00"),
        date("3000-01-01"),
    );
    assert_eq!(expected, trigger.to_php_string());
}

fn create_trigger(interval: &str) -> PeriodicalTrigger {
    PeriodicalTrigger::new(
        interval,
        Some("2023-03-19 13:45".into()),
        Some("2023-06-19".into()),
    )
    .unwrap()
}

fn get_next_run_dates(
    from: &DateTimeImmutable,
    trigger: &dyn TriggerInterface,
    count: usize,
) -> Vec<DateTimeImmutable> {
    let mut dates = Vec::new();
    let mut next = from.clone();
    for _ in 0..count {
        let Some(date) = trigger.get_next_run_date(&next).unwrap() else {
            break;
        };
        next = date.clone();
        dates.push(date);
    }
    dates
}

#[rstest]
#[case::data_set_0("next tuesday", &[
    "2023-03-21 13:45:00", "2023-03-28 13:45:00", "2023-04-04 13:45:00", "2023-04-11 13:45:00",
    "2023-04-18 13:45:00", "2023-04-25 13:45:00", "2023-05-02 13:45:00", "2023-05-09 13:45:00",
    "2023-05-16 13:45:00", "2023-05-23 13:45:00", "2023-05-30 13:45:00", "2023-06-06 13:45:00",
    "2023-06-13 13:45:00",
])]
#[case::data_set_1("last day of next month", &["2023-04-30 13:45:00", "2023-05-31 13:45:00"])]
#[case::data_set_2("first monday of next month", &["2023-04-03 13:45:00", "2023-05-01 13:45:00", "2023-06-05 13:45:00"])]
fn testGetNextRunDates(#[case] interval: &str, #[case] expected: &[&str]) {
    let expected: Vec<DateTimeImmutable> = expected.iter().map(|d| date(d)).collect();
    assert_eq!(
        expected,
        get_next_run_dates(&date("2023-03-19 13:45"), &create_trigger(interval), 20)
    );
}

#[rstest]
#[case::weekday_name_matching_the_current_day(
    "Monday",
    "2024-11-25 15:53:20",
    "2024-11-25 15:53:20"
)]
#[case::weekday_name_stalling_after_one_advance(
    "Monday",
    "2024-11-26 15:53:20",
    "2024-12-31 00:00:00"
)]
#[case::backward_moving_interval("1 day ago", "2024-11-25 15:53:20", "2024-11-25 15:53:20")]
#[case::comma_separated_weekdays(
    "Monday, Thursday, Saturday",
    "2024-11-25 15:53:20",
    "2024-12-31 00:00:00"
)]
fn testThrowsWhenIntervalDoesNotMoveTheRunDateForward(
    #[case] interval: &str,
    #[case] from: &str,
    #[case] run: &str,
) {
    let trigger = PeriodicalTrigger::new(interval, Some(date(from).into()), None).unwrap();

    let error = trigger.get_next_run_date(&date(run)).unwrap_err();
    assert_eq!(error.class(), &Class::InvalidArgument);
    assert!(error.message().contains(&format!(
        "The interval of the \"every {interval}\" trigger does not move the run date forward. Consider using a cron expression instead."
    )));
}

#[rstest]
#[case::data_set_0(0, "@0", Some("2020-02-20T02:00:00+02:00"))]
#[case::data_set_1(0, "2020-02-20T01:40:00+02:00", Some("2020-02-20T02:00:00+02:00"))]
#[case::data_set_2(0, "2020-02-20T01:59:00+02:00", Some("2020-02-20T02:00:00+02:00"))]
#[case::data_set_3(0, "2020-02-20T02:00:00+02:00", Some("2020-02-20T02:10:00+02:00"))]
#[case::data_set_4(0, "2020-02-20T02:05:00+02:00", Some("2020-02-20T02:10:00+02:00"))]
#[case::data_set_5(
    0,
    "2020-02-20T02:49:59.999999+02:00",
    Some("2020-02-20T02:50:00+02:00")
)]
#[case::data_set_6(0, "2020-02-20T02:50:00+02:00", None)]
#[case::data_set_7(0, "2020-02-20T03:00:00+02:00", None)]
#[case::data_set_8(1, "2020-02-20T02:59:59.999999Z", Some("2020-02-20T03:00:00Z"))]
#[case::data_set_9(1, "2020-02-20T03:00:00Z", None)]
#[case::from_equals_until_run_more_than_one_interval_before_from(2, "2020-02-20T01:40:00Z", None)]
#[case::from_after_until_run_before_until(3, "2020-02-20T01:40:00Z", None)]
fn testGetNextRunDateAgain(
    #[case] trigger_index: usize,
    #[case] last_run: &str,
    #[case] expected: Option<&str>,
) {
    let (from, until) = [
        ("2020-02-20T02:00:00+02:00", "2020-02-20T03:00:00+02:00"),
        ("2020-02-20T02:00:00Z", "2020-02-20T03:01:00Z"),
        ("2020-02-20T02:00:00Z", "2020-02-20T02:00:00Z"),
        ("2020-02-20T03:00:00Z", "2020-02-20T02:00:00Z"),
    ][trigger_index];
    let trigger = trigger(600, date(from), date(until));
    assert_eq!(
        expected.map(date),
        trigger.get_next_run_date(&date(last_run)).unwrap()
    );
}

#[test]
fn testFloatInterval() {
    let from = date_in("2026-11-09 10:00:00", "UTC");

    let trigger = PeriodicalTrigger::new(1.5, Some((&from).into()), None).unwrap();
    assert_eq!("every 1.5 seconds", trigger.to_php_string());
    assert_eq!(
        "10:00:01.500000",
        trigger
            .get_next_run_date(&from)
            .unwrap()
            .unwrap()
            .format("H:i:s.u")
    );

    let trigger = PeriodicalTrigger::new(0.1, Some((&from).into()), None).unwrap();
    let mut run = from;
    for _ in 0..10 {
        run = trigger.get_next_run_date(&run).unwrap().unwrap();
    }
    assert_eq!("10:00:01.000000", run.format("H:i:s.u"));
}

#[rstest]
#[case::from_now(3600.into(), "now", "+1 day", Some("2020-01-01 07:00:00"))]
#[case::from_a_time_of_day("1 day".into(), "08:00", "3000-01-01", Some("2020-01-01 08:00:00"))]
#[case::until_a_relative_date(3600.into(), "2020-01-01 05:00:00", "+30 minutes", None)]
fn testRelativeDatesAreResolvedWithTheClock(
    #[case] interval: Frequency,
    #[case] from: &str,
    #[case] until: &str,
    #[case] expected: Option<&str>,
) {
    let _clock = ClockSensitiveTrait::before_test();
    ClockSensitiveTrait::mock_time("2020-01-01 06:00:00").unwrap();

    let trigger = trigger(interval, from, until);

    assert_eq!(
        expected.map(date),
        trigger
            .get_next_run_date(&date("2020-01-01 06:00:00"))
            .unwrap()
    );
}

#[test]
fn testRelativeDatesAreReadInTheDefaultTimezone() {
    let _clock = ClockSensitiveTrait::before_test();
    ClockSensitiveTrait::mock_time(date_in("2030-01-01 06:00:00", "Pacific/Kiritimati")).unwrap();

    let next_run = PeriodicalTrigger::new(3600, Some("now".into()), None)
        .unwrap()
        .get_next_run_date(&Clock::get().now())
        .unwrap()
        .unwrap();

    assert_eq!(
        date_in("2030-01-01 07:00:00", "Pacific/Kiritimati"),
        next_run
    );
    assert_eq!(
        date_default_timezone_get().get_name(),
        next_run.get_timezone().get_name()
    );
}

/// The next runs after `from`, one after the other, as `Y-m-d H:i:sP`;
/// `None` ends the list.
fn following_runs(
    trigger: &PeriodicalTrigger,
    from: &DateTimeImmutable,
    count: usize,
) -> Vec<Option<String>> {
    let mut runs = Vec::new();
    let mut run = from.clone();
    for _ in 0..count {
        let next = trigger.get_next_run_date(&run).unwrap();
        runs.push(next.as_ref().map(|next| next.format("Y-m-d H:i:sP")));
        let Some(next) = next else {
            break;
        };
        run = next;
    }
    runs
}

fn expected_runs(expected: &[Option<&str>]) -> Vec<Option<String>> {
    expected.iter().map(|run| run.map(str::to_owned)).collect()
}

#[rstest]
#[case::iso("P1D".into())]
#[case::text("1 day".into())]
#[case::interval(interval("P1D").into())]
fn testCalendarIntervalKeepsTheWallClockTimeAfterANonexistentTime(#[case] interval: Frequency) {
    let from = date_in("2026-03-27 02:30:00", "Europe/Paris");
    let trigger = PeriodicalTrigger::new(interval, Some((&from).into()), None).unwrap();

    // 2026-03-29 02:30 does not exist in Europe/Paris: that run is moved to
    // 03:30, the next ones are not
    assert_eq!(
        expected_runs(&[
            Some("2026-03-28 02:30:00+01:00"),
            Some("2026-03-29 03:30:00+02:00"),
            Some("2026-03-30 02:30:00+02:00"),
            Some("2026-03-31 02:30:00+02:00"),
            Some("2026-04-01 02:30:00+02:00"),
        ]),
        following_runs(&trigger, &from, 5)
    );
}

#[rstest]
#[case::week_nonexistent_time("P1W", "2026-03-22 02:30:00", None, &[
    Some("2026-03-29 03:30:00+02:00"),
    Some("2026-04-05 02:30:00+02:00"),
    Some("2026-04-12 02:30:00+02:00"),
])]
#[case::months_nonexistent_time("P3M", "2025-12-29 02:30:00", None, &[
    Some("2026-03-29 03:30:00+02:00"),
    Some("2026-06-29 02:30:00+02:00"),
    Some("2026-09-29 02:30:00+02:00"),
])]
#[case::day_repeated_time_keeps_the_first_occurrence("P1D", "2026-10-24 02:30:00", None, &[
    Some("2026-10-25 02:30:00+02:00"),
    Some("2026-10-26 02:30:00+01:00"),
])]
#[case::week_repeated_time_keeps_the_first_occurrence("P1W", "2026-10-18 02:30:00", None, &[
    Some("2026-10-25 02:30:00+02:00"),
    Some("2026-11-01 02:30:00+01:00"),
])]
#[case::until_before_the_moved_run("P1D", "2026-03-27 02:30:00", Some("2026-03-29 03:00:00"), &[
    Some("2026-03-28 02:30:00+01:00"),
    None,
])]
#[case::until_inside_the_repeated_hour_after_the_first_occurrence(
    "P1D", "2026-10-24 02:30:00", Some("2026-10-25 02:15:00+01:00"), &[
    Some("2026-10-25 02:30:00+02:00"),
    None,
])]
#[case::until_after_the_moved_run("P1D", "2026-03-27 02:30:00", Some("2026-03-29 03:31:00"), &[
    Some("2026-03-28 02:30:00+01:00"),
    Some("2026-03-29 03:30:00+02:00"),
    None,
])]
fn testCalendarIntervalAcrossClockChanges(
    #[case] interval: &str,
    #[case] from: &str,
    #[case] until: Option<&str>,
    #[case] expected: &[Option<&str>],
) {
    let from = date_in(from, "Europe/Paris");
    let until = until.map_or_else(
        || date("3000-01-01"),
        |until| date_in(until, "Europe/Paris"),
    );
    let trigger = trigger(interval, &from, until);

    assert_eq!(
        expected_runs(expected),
        following_runs(&trigger, &from, expected.len())
    );
}

#[test]
fn testCalendarIntervalPreservesMicrosecondsDuringARepeatedHour() {
    let from = date_in("2026-10-24 02:30:00.123456", "Europe/Paris");
    let trigger = trigger("P1D", &from, date("2026-10-25 01:00:00 UTC"));

    assert_eq!(
        "2026-10-25 02:30:00.123456+02:00",
        trigger
            .get_next_run_date(&from)
            .unwrap()
            .unwrap()
            .format("Y-m-d H:i:s.uP")
    );
}

// Pacific/Apia skipped 2011-12-30: the runs of 12-30 and 12-31 are the same
// instant
#[rstest]
#[case::start(
    "2011-12-29 10:00:00",
    "2011-12-29 10:00:00",
    "2011-12-31 10:00:00+14:00"
)]
#[case::start_and_23_hours(
    "2011-12-29 10:00:00",
    "2011-12-31 09:00:00",
    "2011-12-31 10:00:00+14:00"
)]
#[case::after_the_skipped_day(
    "2011-12-29 10:00:00",
    "2011-12-31 10:00:00+14:00",
    "2012-01-01 10:00:00+14:00"
)]
#[case::years_later(
    "2011-01-01 10:00:00",
    "2026-01-01 10:00:00",
    "2026-01-02 10:00:00+13:00"
)]
fn testCalendarIntervalWhenAWholeLocalDayDoesNotExist(
    #[case] from: &str,
    #[case] run: &str,
    #[case] expected: &str,
) {
    let from = date_in(from, "Pacific/Apia");
    let trigger = PeriodicalTrigger::new("P1D", Some((&from).into()), None).unwrap();

    assert_eq!(
        vec![Some(expected.to_owned())],
        following_runs(&trigger, &date_in(run, "Pacific/Apia"), 1)
    );
}

#[rstest]
#[case::until_is_from("+0 day")]
#[case::until_before_from("-1 day")]
fn testNoRunWhenTheEndDateIsNotAfterTheStartDate(#[case] until: &str) {
    let from = date_in("2026-03-27 02:30:00", "Europe/Paris");
    let run = from.modify("-3 days").unwrap();
    let trigger = trigger("P1D", &from, from.modify(until).unwrap());

    assert_eq!(None, trigger.get_next_run_date(&run).unwrap());
}
