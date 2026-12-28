//! Upstream: symfony/notifier Tests/Message/EmailMessageTest.php

use php2rs_rustfony_notifier::Notification;
use php2rs_rustfony_notifier::message::EmailMessage;
use php2rs_rustfony_notifier::recipient::Recipient;

#[test]
fn testEnsureNonEmptyEmailOnCreationFromNotification() {
    let error = EmailMessage::from_notification(
        &Notification::shared("", &[]),
        &Recipient::new("", "+3312345678").expect("recipient"),
    )
    .expect_err("InvalidArgumentException");

    assert!(error.is_a("InvalidArgumentException"));
    assert_eq!(
        "\"Symfony\\Component\\Notifier\\Message\\EmailMessage\" needs an email, it cannot be empty.",
        error.message()
    );
}
