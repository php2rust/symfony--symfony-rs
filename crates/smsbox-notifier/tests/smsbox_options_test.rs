//! Upstream: symfony/smsbox-notifier Tests/SmsboxOptionsTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_smsbox_notifier::SmsboxOptions;
use php2rs_rustfony_smsbox_notifier::enums::{Charset, Day, Mode, Strategy, Udh};
use rstest::rstest;
use symfony_notifier::Result;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::test::assert_same_array;

const INVALID_ARGUMENT: &str = "Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException";

const EITHER: &str = "Either Symfony\\Component\\Notifier\\Bridge\\Smsbox\\SmsboxOptions::dateTime() or Symfony\\Component\\Notifier\\Bridge\\Smsbox\\SmsboxOptions::date() and Symfony\\Component\\Notifier\\Bridge\\Smsbox\\SmsboxOptions::hour() must be called, but not both.";

fn assert_error(result: Result<SmsboxOptions>, class: &str, message: &str) {
    let error = result.expect_err("an exception");
    assert!(
        error.is_a(class),
        "{}: {}",
        error.class_name(),
        error.message()
    );
    assert_eq!(message, error.message());
}

fn date(modifier: &str) -> DateTimeImmutable {
    DateTimeImmutable::new(modifier, None).unwrap()
}

#[test]
fn testSmsboxOptions() {
    let smsbox_options = SmsboxOptions::default()
        .mode(Mode::Expert)
        .sender("SENDER")
        .strategy(Strategy::Marketing)
        .charset(Charset::Utf8)
        .udh(Udh::DisabledConcat)
        .max_parts(2)
        .unwrap()
        .validity(100)
        .unwrap()
        .dest_iso("FR")
        .unwrap();

    assert_same_array(
        PhpArray::from_iter([
            ("mode", Value::from("Expert")),
            ("sender", Value::from("SENDER")),
            ("strategy", Value::Int(4)),
            ("charset", Value::from("utf-8")),
            ("udh", Value::Int(0)),
            ("max_parts", Value::Int(2)),
            ("validity", Value::Int(100)),
            ("dest_iso", Value::from("FR")),
        ]),
        smsbox_options.to_array(),
    );
}

#[test]
fn testSmsboxOptionsInvalidDestIso() {
    let result = SmsboxOptions::default()
        .mode(Mode::Expert)
        .sender("SENDER")
        .strategy(Strategy::Marketing)
        .dest_iso("X1");

    assert_error(
        result,
        INVALID_ARGUMENT,
        "The country code \"X1\" is not valid.",
    );
}

#[test]
fn testDateIsCalledWithDateTime() {
    let result = SmsboxOptions::default()
        .date_time(&date("+1 day"))
        .and_then(|options| options.date("01/01/2021"));

    assert_error(result, INVALID_ARGUMENT, EITHER);
}

#[test]
fn testDateInWrongFormat() {
    let result = SmsboxOptions::default().date("01/2021");

    assert_error(
        result,
        "DateMalformedStringException",
        "The date must be in DD/MM/YYYY format.",
    );
}

#[test]
fn testHourIsCalledWithDateTime() {
    let result = SmsboxOptions::default()
        .date_time(&date("+1 day"))
        .and_then(|options| options.hour("12:00"));

    assert_error(result, INVALID_ARGUMENT, EITHER);
}

#[test]
fn testHourInWrongFormat() {
    let result = SmsboxOptions::default().hour("12:00:00");

    assert_error(
        result,
        "DateMalformedStringException",
        "Hour must be in HH:MM format.",
    );
}

#[test]
fn testDateTimeIsCalledWithDate() {
    let result = SmsboxOptions::default()
        .date("01/01/2021")
        .and_then(|options| options.date_time(&date("+1 day")));

    assert_error(result, INVALID_ARGUMENT, EITHER);
}

#[test]
fn testDateTimeIsCalledWithHour() {
    let result = SmsboxOptions::default()
        .hour("12:00")
        .and_then(|options| options.date_time(&date("+1 day")));

    assert_error(result, INVALID_ARGUMENT, EITHER);
}

#[test]
fn testDateTimeIsInPast() {
    let result = SmsboxOptions::default().date_time(&date("-1 day"));

    assert_error(
        result,
        INVALID_ARGUMENT,
        "The given DateTime must be greater to the current date.",
    );
}

#[rstest]
#[case::d0(0)]
#[case::d1(9)]
fn testMaxPartIsInvalid(#[case] max_part: i64) {
    let result = SmsboxOptions::default().max_parts(max_part);

    assert_error(
        result,
        INVALID_ARGUMENT,
        &format!(
            "The \"max_parts\" option must be an integer between 1 and 8, got \"{max_part}\"."
        ),
    );
}

#[rstest]
#[case::d0(4)]
#[case::d1(1441)]
fn testValidityIsInvalid(#[case] validity: i64) {
    let result = SmsboxOptions::default().validity(validity);

    assert_error(
        result,
        INVALID_ARGUMENT,
        &format!(
            "The \"validity\" option must be an integer between 5 and 1440, got \"{validity}\"."
        ),
    );
}

#[test]
fn testDayMinIsAfterMax() {
    let result = SmsboxOptions::default().days_min_max(Day::Sunday, Day::Friday);

    assert_error(
        result,
        INVALID_ARGUMENT,
        "The minimum day must be before the maximum day or the same.",
    );
}

#[test]
fn testHourIsNegative() {
    let result = SmsboxOptions::default().hours_min_max(-1, 12);

    assert_error(
        result,
        INVALID_ARGUMENT,
        "The minimum hour must be greater than 0 and lower than the maximum hour.",
    );
}

#[test]
fn testMinHourIsAfterMax() {
    let result = SmsboxOptions::default().hours_min_max(12, 11);

    assert_error(
        result,
        INVALID_ARGUMENT,
        "The minimum hour must be greater than 0 and lower than the maximum hour.",
    );
}

#[test]
fn testMaxHourIsOutOfBounds() {
    let result = SmsboxOptions::default().hours_min_max(0, 24);

    assert_error(
        result,
        INVALID_ARGUMENT,
        "The maximum hour must be lower or equal to 23.",
    );
}
