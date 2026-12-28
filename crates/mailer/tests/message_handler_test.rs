//! Upstream: symfony/mailer Tests/Messenger/MessageHandlerTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_rustfony_mailer::SharedMessage;
use php2rs_rustfony_mailer::messenger::throwable::MailerThrowable;
use php2rs_rustfony_mailer::messenger::{MessageHandler, SendEmailMessage};
use symfony_messenger::exception::{ExceptionClass, MessengerException, downcast};
use symfony_mime::raw_message::RawMessage;
use symfony_rate_limiter::{Error, RateLimit};

use crate::support::{RateLimitedTransport, envelope};

#[test]
fn testRateLimitedSendIsMarkedForRetry() {
    let retry_after = DateTimeImmutable::new("+30 seconds", None).expect("a date");
    let rate_limit = RateLimit::new(0, retry_after, false, 2);
    let transport = RateLimitedTransport::always(rate_limit.clone());

    let handler = MessageHandler::new(transport);
    let envelope = envelope("fabien@example.com", "helene@example.com");

    let error = handler
        .invoke(&SendEmailMessage::new(
            SharedMessage::from(RawMessage::new("")),
            Some(envelope),
        ))
        .expect_err("The rate limited send should not have succeeded.");
    let exception = downcast::<MessengerException>(&error).expect("a messenger exception");
    assert_eq!(
        "Rate limit for mailer transport exceeded.",
        exception.message.to_string_lossy()
    );
    let ExceptionClass::RecoverableMessageHandling {
        retry_delay: Some(retry_delay),
        ..
    } = exception.class
    else {
        panic!("a RecoverableMessageHandlingException with a delay");
    };
    assert!(retry_delay > 0);
    assert!(retry_delay <= 30_000);
    let previous = exception.previous.as_ref().expect("the previous exception");
    assert!(
        previous.is_a("Symfony\\Component\\RateLimiter\\Exception\\RateLimitExceededException")
    );
    assert_eq!(
        Some(&rate_limit),
        MailerThrowable::error_of(previous)
            .original::<Error>()
            .and_then(Error::get_rate_limit)
    );
}
