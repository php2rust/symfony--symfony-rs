//! Port of Tests/RecurringMessageTest.php.
//!
//! Upstream: symfony/scheduler Tests/RecurringMessageTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::{
    DateTimeImmutable, DateTimeZone, date_default_timezone_get, date_default_timezone_set,
};
use php2rs_compatibility_tools::value::Object;
use php2rs_compatibility_tools::value::object::StringableObject;
use php2rs_rustfony_scheduler::RecurringMessage;
use php2rs_rustfony_scheduler::exception::Class;
use php2rs_rustfony_scheduler::trigger::{DateInput, TimeZone};
#[cfg(feature = "messenger")]
use symfony_messenger::Envelope;

use crate::support::{date, std_class};

const DUMMY_STRINGABLE_MESSAGE: &str =
    "Symfony\\Component\\Scheduler\\Tests\\DummyStringableMessage";

/// `new DummyStringableMessage()`: `__toString()` gives `'my task'`.
fn dummy_stringable_message() -> Object {
    Arc::new(StringableObject::new(DUMMY_STRINGABLE_MESSAGE, "my task"))
}

#[cfg(feature = "messenger")]
fn envelope(message: Object) -> Object {
    Envelope::new(message, Vec::new()).into_object()
}

#[test]
fn testCanCreateHashedCronMessage() {
    let object = dummy_stringable_message();

    assert_eq!(
        "30 0 * * *",
        RecurringMessage::cron("#midnight", Arc::clone(&object), None)
            .unwrap()
            .get_trigger()
            .to_php_string()
    );
    assert_eq!(
        "30 0 * * 3",
        RecurringMessage::cron("#weekly", object, None)
            .unwrap()
            .get_trigger()
            .to_php_string()
    );
}

#[test]
fn testHashedCronContextIsRequiredIfMessageIsNotStringable() {
    let error = RecurringMessage::cron("#midnight", std_class(), None).unwrap_err();
    assert_eq!(error.class(), &Class::InvalidArgument);
}

#[test]
fn testNthWeekdayCronDoesNotRequireAStringableMessage() {
    assert_eq!(
        "0 9 * * 1#2",
        RecurringMessage::cron("0 9 * * 1#2", std_class(), None)
            .unwrap()
            .get_trigger()
            .to_php_string()
    );
}

#[test]
#[cfg(feature = "messenger")]
fn testHashedCronExpressionIsBuiltFromTheMessageInsideTheEnvelope() {
    let message = dummy_stringable_message();

    assert_eq!(
        RecurringMessage::cron("#midnight", Arc::clone(&message), None)
            .unwrap()
            .get_trigger()
            .to_php_string(),
        RecurringMessage::cron("#midnight", envelope(message), None)
            .unwrap()
            .get_trigger()
            .to_php_string(),
    );
}

#[test]
#[cfg(feature = "messenger")]
fn testTaskIsDescribedByTheMessageInsideTheEnvelope() {
    let message =
        RecurringMessage::cron("* * * * *", envelope(dummy_stringable_message()), None).unwrap();

    assert_eq!(
        Some(format!("{DUMMY_STRINGABLE_MESSAGE} (my task)")),
        message.get_provider().to_php_string()
    );
}

#[test]
#[cfg(feature = "messenger")]
fn testEnvelopeIsTheMessageThatGetsDispatched() {
    let envelope = envelope(dummy_stringable_message());
    let message = RecurringMessage::cron("* * * * *", Arc::clone(&envelope), None).unwrap();
    let context = php2rs_rustfony_scheduler::generator::MessageContext::new(
        "dummy",
        message.get_id(),
        Arc::clone(message.get_trigger()),
        php2rs_compatibility_tools::date::DateTimeImmutable::now(),
        None,
    );

    assert!(crate::support::same_objects(
        &[envelope],
        &message.get_messages(&context).collect()
    ));
}

#[test]
fn testPeriodicMessageIdUsesConfiguredBounds() {
    let every = |from: Option<DateInput>| {
        RecurringMessage::every(86400, std_class(), from, None)
            .unwrap()
            .get_id()
    };
    assert_eq!("9f927b4f", every(None));
    assert_eq!(every(Some("now".into())), every(Some("now".into())));

    let day = |from: DateTimeImmutable| {
        RecurringMessage::every("1 day", std_class(), Some(from.into()), None)
            .unwrap()
            .get_id()
    };
    let from = date("2024-08-01 12:00:00.123456 Europe/London");
    let id = day(from.clone());
    assert_ne!(id, day(from.modify("+1 microsecond").unwrap()));
    assert_ne!(
        id,
        day(from.set_timezone(&DateTimeZone::new("Africa/Lagos").unwrap()))
    );
}

#[test]
fn testPeriodicMessageIdDoesNotDependOnTheDefaultTimezone() {
    let id = || {
        RecurringMessage::every("1 day", std_class(), Some("09:00 UTC".into()), None)
            .unwrap()
            .get_id()
    };
    let timezone = date_default_timezone_get();

    date_default_timezone_set("UTC");
    let expected = id();
    date_default_timezone_set("Europe/Paris");
    let actual = id();
    date_default_timezone_set(&timezone.get_name());

    assert_eq!(expected, actual);
}

#[test]
fn testCronMessageIdDependsOnTheTimezone() {
    let cron = |timezone: Option<TimeZone>| {
        RecurringMessage::cron("0 9 * * *", std_class(), timezone).unwrap()
    };
    let paris = cron(Some("Europe/Paris".into()));
    let tokyo = cron(Some("Asia/Tokyo".into()));

    assert_eq!("e78bf012", cron(None).get_id());
    assert_eq!("0 9 * * *", paris.get_trigger().to_php_string());
    assert_ne!(paris.get_id(), tokyo.get_id());
    assert_ne!(
        paris.with_jitter(60).get_id(),
        tokyo.with_jitter(60).get_id()
    );
    assert_eq!(
        paris.get_id(),
        cron(Some(DateTimeZone::new("Europe/Paris").unwrap().into())).get_id()
    );
}

#[test]
#[expect(clippy::redundant_clone, reason = "PHP's `clone $message1`")]
fn testUniqueId() {
    let message1 = RecurringMessage::cron("* * * * *", std_class(), None).unwrap();
    let message2 = RecurringMessage::cron("* 5 * * *", std_class(), None).unwrap();

    assert_eq!(message1.get_id(), message1.clone().get_id());
    assert_ne!(message1.get_id(), message2.get_id());
}
