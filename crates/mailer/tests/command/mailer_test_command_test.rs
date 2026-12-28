//! Port of Symfony\Component\Mailer\Tests\Command\MailerTestCommandTest.php.
//!
//! The PHPUnit mock of `TransportInterface` is the [`MockTransport`] of
//! the support module: it records each message, and `expects(once())`
//! checks the number of calls.
//!
//! Upstream: symfony/mailer Tests/Command/MailerTestCommandTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_mailer::SharedMessage;
use php2rs_rustfony_mailer::command::MailerTestCommand;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_mime::AnyMessage;
use symfony_mime::header::HeaderBody;
use symfony_mime::part::Body;

use crate::support::{Behavior, MockTransport};

/// What the callback of `->with(self::callback(...))` reads from the
/// message: `null` when the message is not an `Email` (the callback's
/// `Email $message` parameter would throw a `TypeError`).
type Seen<T> = Arc<Mutex<Vec<Option<T>>>>;

/// A mock transport whose callback reads `read` from each `Email`.
fn mock<T: Send + 'static>(
    read: impl Fn(&symfony_mime::Email) -> T + Send + Sync + 'static,
) -> (Arc<MockTransport>, Seen<T>) {
    let seen: Seen<T> = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&seen);
    let mailer = MockTransport::inspecting(
        "mock",
        vec![Behavior::Null],
        move |message: &SharedMessage| {
            let value = match &*message.lock() {
                AnyMessage::Email(email) => Some(read(email)),
                _ => None,
            };
            record
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(value);
        },
    );
    (mailer, seen)
}

/// The values the callback saw.
fn seen<T>(seen: &Seen<T>) -> Vec<Option<T>> {
    std::mem::take(&mut *seen.lock().unwrap_or_else(PoisonError::into_inner))
}

#[test]
fn testSendsEmail() {
    let from = "from@example.com";
    let to = "to@example.com";
    let subject = "Foobar";
    let body = "Lorem ipsum dolor sit amet.";

    let (mailer, values) = mock(|message| {
        (
            message.get_from()[0].get_address().to_vec(),
            message.get_to()[0].get_address().to_vec(),
            message.get_subject(),
            message.get_text_body().cloned(),
        )
    });

    let mut tester =
        CommandTester::new(MailerTestCommand::command(mailer.shared()).expect("command"));
    let mut input = PhpArray::new();
    input.insert("to", Value::from(to));
    input.insert("--from", Value::from(from));
    input.insert("--subject", Value::from(subject));
    input.insert("--body", Value::from(body));
    tester
        .execute(input, ExecuteOptions::default())
        .expect("execute");

    assert_eq!(1, mailer.calls());
    assert_eq!(
        vec![Some((
            from.as_bytes().to_vec(),
            to.as_bytes().to_vec(),
            Some(subject.as_bytes().to_vec()),
            Some(Body::from(body)),
        ))],
        seen(&values)
    );
}

#[test]
fn testUsesCustomTransport() {
    let transport = "foobar";

    let (mailer, values) = mock(|message| message.get_headers().get_header_body("X-Transport"));

    let mut tester =
        CommandTester::new(MailerTestCommand::command(mailer.shared()).expect("command"));
    let mut input = PhpArray::new();
    input.insert("to", Value::from("to@example.com"));
    input.insert("--transport", Value::from(transport));
    tester
        .execute(input, ExecuteOptions::default())
        .expect("execute");

    assert_eq!(1, mailer.calls());
    assert_eq!(
        vec![Some(Some(HeaderBody::Text(transport.as_bytes().to_vec())))],
        seen(&values)
    );
}
