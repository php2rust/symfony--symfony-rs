//! Upstream: symfony/messenger Tests/Failure/FailedMessageFilterTest.php

use std::sync::Arc;

use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::failure::FailedMessageFilter;
use php2rs_rustfony_messenger::stamp::RedeliveryStamp;
use rstest::rstest;
use symfony_clock::php::DateTimeImmutable;

use crate::support::{DUMMY_MESSAGE, dummy_message, std_class};

fn date(time: &str) -> DateTimeImmutable {
    DateTimeImmutable::new(time, None).unwrap()
}

fn of_class(class: &str, failed_after: Option<&str>) -> FailedMessageFilter {
    FailedMessageFilter::new(Some(class.to_owned()), failed_after.map(date), None)
}

/// `new Envelope(new DummyMessage('a'))`.
fn envelope() -> Envelope {
    Envelope::new(dummy_message("a"), vec![])
}

/// The envelope that failed on 2024-05-01 at 09:00.
fn failed_envelope() -> Envelope {
    let redelivery = RedeliveryStamp::new(0, Some(date("2024-05-01 09:00")));
    Envelope::new(dummy_message("a"), vec![Arc::new(redelivery)])
}

#[test]
fn testAnEmptyFilterMatchesEverything() {
    let filter = FailedMessageFilter::new(None, None, None);

    assert!(filter.is_empty());
    assert!(filter.matches(&envelope()));
}

#[test]
fn testClassFilter() {
    let filter = of_class(DUMMY_MESSAGE, None);

    assert!(!filter.is_empty());
    assert!(filter.matches(&envelope()));
    assert!(!filter.matches(&Envelope::new(std_class(), vec![])));
}

#[test]
fn testTimeWindowNeverSelectsAMessageWithNoKnownFailureTime() {
    let filter = FailedMessageFilter::new(None, Some(date("2024-05-01 08:00")), None);

    assert!(!filter.matches(&envelope()));
}

#[rstest]
#[case::after_before_the_failure(Some("2024-05-01 08:00"), None, true)]
#[case::after_exactly_at_the_failure(Some("2024-05-01 09:00"), None, true)]
#[case::after_past_the_failure(Some("2024-05-01 10:00"), None, false)]
#[case::before_past_the_failure(None, Some("2024-05-01 10:00"), true)]
#[case::before_exactly_at_the_failure(None, Some("2024-05-01 09:00"), true)]
#[case::before_ahead_of_the_failure(None, Some("2024-05-01 08:00"), false)]
#[case::both_surrounding(Some("2024-05-01 08:00"), Some("2024-05-01 10:00"), true)]
#[case::both_excluding(Some("2024-05-01 10:00"), Some("2024-05-01 11:00"), false)]
fn testTimeWindowBoundsAreInclusive(
    #[case] after: Option<&str>,
    #[case] before: Option<&str>,
    #[case] expected: bool,
) {
    let filter = FailedMessageFilter::new(None, after.map(date), before.map(date));

    assert_eq!(expected, filter.matches(&failed_envelope()));
}

#[test]
fn testClassAndTimeWindowAreCombined() {
    let envelope = failed_envelope();

    assert!(!of_class("stdClass", Some("2024-05-01 08:00")).matches(&envelope));
    assert!(of_class(DUMMY_MESSAGE, Some("2024-05-01 08:00")).matches(&envelope));
}
