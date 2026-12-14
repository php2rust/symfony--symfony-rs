//! Port of Tests/RecurringMessageTest.php.
//!
//! Upstream: symfony/scheduler Tests/RecurringMessageTest.php

use std::sync::Arc;

use php_value::Object;
use php_value::object::StringableObject;
#[cfg(feature = "messenger")]
use symfony_messenger::Envelope;
use symfony_scheduler::RecurringMessage;
use symfony_scheduler::exception::Class;

use crate::support::std_class;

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
    let context = symfony_scheduler::generator::MessageContext::new(
        "dummy",
        message.get_id(),
        Arc::clone(message.get_trigger()),
        php_date::DateTimeImmutable::now(),
        None,
    );

    assert!(crate::support::same_objects(
        &[envelope],
        &message.get_messages(&context).collect()
    ));
}

#[test]
#[expect(clippy::redundant_clone, reason = "PHP's `clone $message1`")]
fn testUniqueId() {
    let message1 = RecurringMessage::cron("* * * * *", std_class(), None).unwrap();
    let message2 = RecurringMessage::cron("* 5 * * *", std_class(), None).unwrap();

    assert_eq!(message1.get_id(), message1.clone().get_id());
    assert_ne!(message1.get_id(), message2.get_id());
}
