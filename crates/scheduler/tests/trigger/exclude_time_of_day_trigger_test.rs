//! Port of Tests/Trigger/ExcludeTimeOfDayTriggerTest.php.
//!
//! Upstream: symfony/scheduler Tests/Trigger/ExcludeTimeOfDayTriggerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_rustfony_scheduler::exception::Class;
use php2rs_rustfony_scheduler::trigger::{
    ExcludeTimeOfDayTrigger, PeriodicalTrigger, Trigger, TriggerInterface,
};
use rstest::rstest;

use crate::support::{StubTrigger, date, date_in};

fn hourly_trigger() -> Trigger {
    StubTrigger::new(|run| Ok(Some(run.modify("+1 hour").unwrap()))).shared()
}

/// `new PeriodicalTrigger($interval, new \DateTimeImmutable($from))`.
fn periodical(interval: i64, from: &str) -> Trigger {
    Arc::new(PeriodicalTrigger::new(interval, Some(date(from).into()), None).unwrap())
}

fn exclude(
    inner: Trigger,
    from: &str,
    until: &str,
    timezone: Option<&str>,
) -> ExcludeTimeOfDayTrigger {
    let timezone = timezone.map(|name| DateTimeZone::new(name).unwrap());
    ExcludeTimeOfDayTrigger::new(inner, from, until, timezone).unwrap()
}

/// `$this->assertEquals($expected, $trigger->getNextRunDate($run))`.
fn assert_next(expected: &str, trigger: &ExcludeTimeOfDayTrigger, run: &str) {
    assert_eq!(
        Some(date(expected)),
        trigger.get_next_run_date(&date(run)).unwrap()
    );
}

#[test]
fn testTheWindowIsExcludedOnEveryDay() {
    let trigger = exclude(hourly_trigger(), "01:00", "04:00", None);

    assert_next("2024-01-01T05:00:00Z", &trigger, "2024-01-01T00:00:00Z");
    assert_next("2024-01-01T06:00:00Z", &trigger, "2024-01-01T05:00:00Z");
    assert_next("2024-01-02T05:00:00Z", &trigger, "2024-01-02T00:00:00Z");
}

#[test]
fn testTheWindowWrapsOverMidnightWhenItEndsBeforeItStarts() {
    let trigger = exclude(hourly_trigger(), "23:00", "04:00", None);

    assert_next("2024-01-02T05:00:00Z", &trigger, "2024-01-01T22:00:00Z");
    assert_next("2024-01-02T05:00:00Z", &trigger, "2024-01-02T01:00:00Z");
    assert_next("2024-01-01T13:00:00Z", &trigger, "2024-01-01T12:00:00Z");
}

#[test]
fn testBothEndsOfTheWindowAreExcluded() {
    let trigger = exclude(hourly_trigger(), "01:00", "04:00", None);

    assert_next("2024-01-01T05:00:00Z", &trigger, "2024-01-01T00:00:00Z");
    assert_next("2024-01-01T05:00:00Z", &trigger, "2024-01-01T03:00:00Z");
}

#[test]
fn testBothEndsOfAWindowWrappingOverMidnightAreExcluded() {
    let trigger = exclude(hourly_trigger(), "23:00", "04:00", None);

    assert_next("2024-01-02T05:00:00Z", &trigger, "2024-01-01T22:00:00Z");
    assert_next("2024-01-02T05:00:00Z", &trigger, "2024-01-02T03:00:00Z");
}

#[test]
fn testTheWindowKeepsItsLocalTimesOnTheDayAnHourIsSkipped() {
    let trigger = exclude(hourly_trigger(), "02:00", "02:30", Some("Europe/Berlin"));

    // on 2026-03-29 the clocks in Berlin go straight from 02:00 to 03:00, so the window never happens
    assert_next("2026-03-29T01:15:00Z", &trigger, "2026-03-29T00:15:00Z");
}

#[test]
fn testTheWindowKeepsItsLocalTimesOnTheDayAnHourIsRepeated() {
    let trigger = exclude(hourly_trigger(), "02:00", "02:30", Some("Europe/Berlin"));

    // on 2026-10-25 Berlin runs 02:15 twice, at 00:15 and at 01:15 UTC, and both are excluded
    assert_next("2026-10-25T02:30:00Z", &trigger, "2026-10-24T23:15:00Z");
    assert_next("2026-10-25T02:30:00Z", &trigger, "2026-10-25T00:15:00Z");
}

#[rstest]
#[case::data_set_0("02:00")]
#[case::data_set_1("02:30")]
fn testTheWindowEndsWhenTheClocksSkipItsEnd(#[case] until: &str) {
    let trigger = exclude(
        periodical(900, "2026-03-29T00:00:00Z"),
        "01:00",
        until,
        Some("Europe/Paris"),
    );

    // on 2026-03-29 the clocks in Paris go straight from 02:00 to 03:00, so 03:00 is the first time of day after the window
    assert_next("2026-03-29T01:00:00Z", &trigger, "2026-03-29T00:00:00Z");
}

#[test]
fn testTheWindowEndsOnTimeTheDayAfterTheClocksSkippedItsEnd() {
    let trigger = exclude(
        periodical(900, "2026-03-29T00:00:00Z"),
        "22:00",
        "02:30",
        Some("Europe/Paris"),
    );

    assert_next("2026-03-30T00:45:00Z", &trigger, "2026-03-29T20:15:00Z");
}

#[test]
fn testTheTimesOfDayARepeatedHourBringsBackBeforeTheWindowAreKept() {
    let trigger = exclude(
        periodical(900, "2026-10-25T00:00:00Z"),
        "02:30",
        "03:00",
        Some("Europe/Paris"),
    );

    // on 2026-10-25 the clocks in Paris go back from 03:00 to 02:00 at 01:00 UTC, so 02:00 comes back before the window starts again
    assert_next("2026-10-25T01:00:00Z", &trigger, "2026-10-25T00:30:00Z");
    assert_next("2026-10-25T02:15:00Z", &trigger, "2026-10-25T01:15:00Z");
}

#[test]
fn testARunMicrosecondsAfterTheEndOfTheWindowIsKept() {
    let trigger = exclude(
        periodical(60, "2024-01-01T00:00:00.25Z"),
        "01:00",
        "04:00",
        None,
    );

    assert_next(
        "2024-01-01T04:00:00.25Z",
        &trigger,
        "2024-01-01T00:59:00.25Z",
    );
    assert_next(
        "2024-01-01T04:00:00.25Z",
        &trigger,
        "2024-01-01T03:59:00.25Z",
    );
}

#[test]
fn testTheWindowIsReadInTheGivenTimezone() {
    let trigger = exclude(hourly_trigger(), "23:00", "04:00", Some("Europe/Skopje"));

    // 22:30 UTC is 23:30 in Skopje, inside the window, which ends at 03:00 UTC
    assert_next("2024-01-02T04:00:00Z", &trigger, "2024-01-01T21:30:00Z");
    assert_next("2024-01-01T21:00:00Z", &trigger, "2024-01-01T20:00:00Z");
}

#[test]
fn testTheInnerTriggerKeepsReceivingDatesInItsOwnTimezone() {
    let timezones = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&timezones);
    let inner = StubTrigger::new(move |run| {
        seen.lock().unwrap().push(run.get_timezone().get_name());

        Ok(Some(run.modify("+1 hour").unwrap()))
    });

    let trigger = exclude(inner.shared(), "09:00", "11:00", Some("Asia/Tokyo"));

    assert_next("2024-01-01T03:00:00Z", &trigger, "2024-01-01T00:00:00Z");
    assert_eq!(vec!["Z", "Z"], *timezones.lock().unwrap());
}

#[test]
fn testTheWindowIsReadInTheTimezoneOfTheRunDateByDefault() {
    let trigger = exclude(hourly_trigger(), "01:00", "04:00", None);

    let tokyo = date_in("2024-01-01T00:00:00", "Asia/Tokyo");

    // 01:00 in Tokyo is inside the window, while the same instant is 16:00 the day before in UTC
    assert_eq!(
        Some(tokyo.modify("+5 hours").unwrap()),
        trigger.get_next_run_date(&tokyo).unwrap()
    );
    assert_next("2023-12-31T16:00:00Z", &trigger, "2023-12-31T15:00:00Z");
}

#[test]
fn testTheSearchSpansAYearOfExcludedWindows() {
    let inner = StubTrigger::new(|run: &DateTimeImmutable| {
        let modifier = if *run < date("2024-12-01T00:00:00Z") {
            "tomorrow 02:00"
        } else {
            "tomorrow 12:00"
        };
        Ok(Some(run.modify(modifier).unwrap()))
    });

    let trigger = exclude(inner.shared(), "01:00", "04:00", None);

    assert_next("2024-12-02T12:00:00Z", &trigger, "2024-01-01T00:00:00Z");
}

#[test]
fn testThereIsNoNextRunDateWhenTheInnerTriggerOnlyRunsInsideTheWindow() {
    let inner = StubTrigger::new(|run| Ok(Some(run.modify("tomorrow 02:00").unwrap())));

    let trigger = exclude(inner.shared(), "01:00", "04:00", None);

    assert_eq!(
        None,
        trigger
            .get_next_run_date(&date("2024-01-01T00:00:00Z"))
            .unwrap()
    );
}

#[test]
fn testThereIsNoNextRunDateWhenTheInnerTriggerHasNone() {
    let trigger = exclude(StubTrigger::null().shared(), "01:00", "04:00", None);

    assert_eq!(
        None,
        trigger
            .get_next_run_date(&date("2024-01-01T00:00:00Z"))
            .unwrap()
    );
}

/// A zone whose rules use a negative DST save, for which php-date gives no
/// transitions: the end of the window is still the change of the clocks.
#[test]
fn window_that_the_clocks_cut_in_a_zone_with_a_negative_dst_save() {
    // on 2026-03-29 the clocks in Dublin go straight from 01:00 to 02:00
    let trigger = exclude(
        periodical(900, "2026-03-29T00:00:00Z"),
        "00:00",
        "01:30",
        Some("Europe/Dublin"),
    );

    assert_next("2026-03-29T01:00:00Z", &trigger, "2026-03-29T00:00:00Z");
}

#[test]
fn testToString() {
    let inner = StubTrigger::null().with_description("every hour").shared();

    assert_eq!(
        "every hour, excluding every day from 23:00:00 until 04:00:00",
        exclude(Arc::clone(&inner), "23:00", "04:00", None).to_php_string()
    );
    assert_eq!(
        "every hour, excluding every day from 23:00:00 until 04:30:15 in Europe/Skopje",
        exclude(inner, "23:00", "04:30:15", Some("Europe/Skopje")).to_php_string()
    );
}

#[rstest]
#[case::data_set_0("24:00")]
#[case::data_set_1("25:00")]
#[case::data_set_2("23:60")]
#[case::data_set_3("23:00:60")]
#[case::data_set_4("23h00")]
#[case::data_set_5("midnight")]
#[case::data_set_6("")]
fn testTimeOfDayMustBeValid(#[case] time: &str) {
    let error = ExcludeTimeOfDayTrigger::new(hourly_trigger(), "23:00", time, None).unwrap_err();

    assert_eq!(&Class::InvalidArgument, error.class());
    assert_eq!(
        format!(
            "The \"$until\" argument of \"Symfony\\Component\\Scheduler\\Trigger\\ExcludeTimeOfDayTrigger\" must be a time of day as \"H:i\" or \"H:i:s\", got \"{time}\"."
        ),
        error.message()
    );
}

#[test]
fn testTheWindowMustNotBeEmpty() {
    let error =
        ExcludeTimeOfDayTrigger::new(hourly_trigger(), "23:00", "23:00:00", None).unwrap_err();

    assert_eq!(&Class::InvalidArgument, error.class());
    assert_eq!(
        "The \"$from\" and \"$until\" arguments of \"Symfony\\Component\\Scheduler\\Trigger\\ExcludeTimeOfDayTrigger\" must not be the same time of day, got \"23:00:00\".",
        error.message()
    );
}

#[rstest]
// on 2026-03-29 the clocks in Paris go from 02:00 to 03:00 at 01:00 UTC,
// and 06:00 is 04:00 UTC
#[case::forward("2026-03-29T05:00:00Z", "2026-03-29T00:30:00Z")]
// on 2026-10-25 the clocks in Paris go back from 03:00 to 02:00 at 01:00
// UTC, and 06:00 is 05:00 UTC
#[case::back("2026-10-25T06:00:00Z", "2026-10-25T00:30:00Z")]
fn testARunAtTheInstantTheClocksChangeInsideTheWindowIsExcluded(
    #[case] expected: &str,
    #[case] run: &str,
) {
    let inner = periodical(3600, "2026-03-01T00:00:00Z");
    assert_next(
        expected,
        &exclude(inner, "00:00", "06:00", Some("Europe/Paris")),
        run,
    );
}
