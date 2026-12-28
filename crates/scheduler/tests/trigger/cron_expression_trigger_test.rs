//! Port of Tests/Trigger/CronExpressionTriggerTest.php.
//!
//! Upstream: symfony/scheduler Tests/Trigger/CronExpressionTriggerTest.php

use std::collections::BTreeSet;

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_rustfony_scheduler::exception::Class;
use php2rs_rustfony_scheduler::trigger::{CronExpressionTrigger, TimeZone, TriggerInterface};
use rstest::rstest;

use crate::support::date;

#[rstest]
#[case::data_set_0("# * * * *", "30 * * * *")]
#[case::data_set_1("# # * * *", "30 0 * * *")]
#[case::data_set_2("# # # * *", "30 0 25 * *")]
#[case::data_set_3("# # # # *", "30 0 25 10 *")]
#[case::data_set_4("# # # # #", "30 0 25 10 5")]
#[case::data_set_5("# # 1,15 1-11 *", "30 0 1,15 1-11 *")]
#[case::data_set_6("# # 1,15 * *", "30 0 1,15 * *")]
#[case::data_set_7("#hourly", "30 * * * *")]
#[case::data_set_8("#daily", "30 0 * * *")]
#[case::data_set_9("#weekly", "30 0 * * 3")]
#[case::data_set_10("#weekly@midnight", "30 0 * * 3")]
#[case::data_set_11("#monthly", "30 0 25 * *")]
#[case::data_set_12("#monthly@midnight", "30 0 25 * *")]
#[case::data_set_13("#yearly", "30 0 25 10 *")]
#[case::data_set_14("#yearly@midnight", "30 0 25 10 *")]
#[case::data_set_15("#annually", "30 0 25 10 *")]
#[case::data_set_16("#annually@midnight", "30 0 25 10 *")]
#[case::data_set_17("#midnight", "30 0 * * *")]
#[case::data_set_18("#(1-15) * * * *", "1 * * * *")]
#[case::data_set_19("#(1-15) * * * #(3-5)", "1 * * * 3")]
#[case::data_set_20("#(1-15) * # * #(3-5)", "1 * 17 * 5")]
#[case::data_set_21("#  # * * *", "30 0 * * *")]
#[case::data_set_22("#\t# * * *", "30 0 * * *")]
#[case::data_set_23(" # # * * * ", "30 0 * * *")]
#[case::data_set_24("#daily ", "30 0 * * *")]
#[case::data_set_25(" #hourly", "30 * * * *")]
fn testHashedExpressionParsing(#[case] input: &str, #[case] expected: &str) {
    let trigger_a = CronExpressionTrigger::from_spec(input, Some("my task"), None).unwrap();
    let trigger_b = CronExpressionTrigger::from_spec(input, Some("my task"), None).unwrap();
    let trigger_c = CronExpressionTrigger::from_spec(input, Some("another task"), None).unwrap();

    assert_eq!(expected, trigger_a.to_php_string());
    assert_eq!(trigger_b.to_php_string(), trigger_a.to_php_string());
    assert_ne!(trigger_c.to_php_string(), trigger_a.to_php_string());
}

#[test]
fn testHashFieldsAreRandomizedIndependently() {
    let text = CronExpressionTrigger::from_spec(
        "#(1-6) #(1-6) #(1-6) #(1-6) #(1-6)",
        Some("some context"),
        None,
    )
    .unwrap()
    .to_php_string();
    let parts: BTreeSet<&str> = text.split(' ').collect();

    assert_ne!(parts.len(), 1);
}

#[test]
fn testFromHashWithStandardExpression() {
    assert_eq!(
        "56 20 1 9 0",
        CronExpressionTrigger::from_spec("56 20 1 9 0", Some("some context"), None)
            .unwrap()
            .to_php_string()
    );
    assert_eq!(
        "0 0 * * *",
        CronExpressionTrigger::from_spec("@daily", None, None)
            .unwrap()
            .to_php_string()
    );
}

#[test]
fn testNthWeekdayIsNotAHashedExpression() {
    let trigger = CronExpressionTrigger::from_spec("0 9 * * 1#2", None, None).unwrap();

    assert_eq!("0 9 * * 1#2", trigger.to_php_string());
    assert_eq!(
        Some(date("2024-01-08 09:00:00")),
        trigger
            .get_next_run_date(&date("2024-01-01 10:00:00"))
            .unwrap()
    );
}

#[test]
fn testHashedExpressionWithNthWeekdayRequiresAContext() {
    let error = CronExpressionTrigger::from_spec("#(0-2) 9 * * 1#2", None, None).unwrap_err();
    assert_eq!(error.class(), &Class::Logic);
}

#[test]
fn testDefaultTimezone() {
    let now = DateTimeImmutable::new("Europe/Paris", None).unwrap();
    let trigger = CronExpressionTrigger::from_spec("0 12 * * *", None, None).unwrap();
    assert_eq!(
        "Europe/Paris",
        trigger
            .get_next_run_date(&now)
            .unwrap()
            .unwrap()
            .get_timezone()
            .get_name()
    );
}

#[test]
fn testTimezoneIsUsed() {
    let now = DateTimeImmutable::new("Europe/Paris", None).unwrap();
    let timezone = DateTimeZone::new("UTC").unwrap();
    let trigger =
        CronExpressionTrigger::from_spec("0 12 * * *", None, Some(TimeZone::Zone(timezone)))
            .unwrap();
    assert_eq!(
        "UTC",
        trigger
            .get_next_run_date(&now)
            .unwrap()
            .unwrap()
            .get_timezone()
            .get_name()
    );
}
