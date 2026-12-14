//! Upstream: symfony/mailer Tests/Transport/Smtp/SmtpTransportTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use rstest::rstest;
use symfony_event_dispatcher::Throwable;
use symfony_event_dispatcher_contracts::{EventDispatcherInterface, EventObject};
use symfony_mailer::SharedMessage;
use symfony_mailer::event::{MessageEvent, SentMessageEvent};
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::smtp::SmtpTransport;
use symfony_mailer::transport::smtp::smtp_transport::assert_response_code;
use symfony_mailer::transport::smtp::stream::SocketStream;
use symfony_mime::Email;
use symfony_mime::part::{Body, DataPart, File};
use symfony_mime::raw_message::RawMessage;

use super::dummy_stream::{DummyStream, Variant};
use super::timeout_buffer_stream::TimeoutBufferStream;
use crate::support::envelope;

/// `CLOCK_TICK_MICROSECONDS`.
const CLOCK_TICK_MICROSECONDS: u64 = 1;

fn raw(text: &str) -> SharedMessage {
    SharedMessage::from(RawMessage::new(text))
}

fn helo_count(commands: &[Vec<u8>]) -> usize {
    commands.iter().filter(|c| c.starts_with(b"HELO")).count()
}

#[test]
fn testToString() {
    let t = SmtpTransport::new(None, None, None);
    assert_eq!("smtps://localhost", t.to_string());

    let t = SmtpTransport::new(
        Some(Box::new(
            SocketStream::new()
                .with_host("127.0.0.1")
                .with_port(2525)
                .without_tls(),
        )),
        None,
        None,
    );
    assert_eq!("smtp://127.0.0.1:2525", t.to_string());
}

#[test]
fn testConnectionIsResetAfterTimeoutToPreventResponseDesync() {
    let stream = TimeoutBufferStream::new();
    let envelope = envelope("sender@example.org", "recipient@example.org");

    let transport = SmtpTransport::new(Some(Box::new(stream.clone())), None, None);
    // A failed send resets lastMessageTime to 0; keep the ping path out of the way.
    transport.set_ping_threshold(i64::MAX);

    // The read of the first message's end-of-DATA reply times out.
    let error = transport
        .send(&raw("Message 1"), Some(&envelope))
        .expect_err("The first message is expected to time out.");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert!(error.message().contains("timed out"));

    // The connection must be closed and re-opened, so the next message goes
    // through cleanly.
    transport
        .send(&raw("Message 2"), Some(&envelope))
        .expect("Message 2");

    assert_eq!(
        2,
        helo_count(&stream.get_commands()),
        "The transport must reconnect after a read timeout."
    );
}

#[test]
fn testConnectionIsResetAfterServiceUnavailableResponse() {
    let stream = DummyStream::new(Variant::FailNextPing);
    let envelope = envelope("sender@example.org", "recipient@example.org");

    let transport = SmtpTransport::new(Some(stream.boxed()), None, None);
    transport.set_ping_threshold(0);
    transport
        .send(&raw("Message 1"), Some(&envelope))
        .expect("Message 1");
    std::thread::sleep(std::time::Duration::from_micros(CLOCK_TICK_MICROSECONDS));

    let error = transport
        .send(&raw("Message 2"), Some(&envelope))
        .expect_err("The second message is expected to receive a service unavailable response.");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert_eq!(421, error.code());

    assert!(
        stream.is_closed(),
        "The transport must disconnect when the server closes the transmission channel."
    );

    // Ensure the next send reconnects because the transport was stopped, not
    // because the ping path happened to detect the closed stream.
    transport.set_ping_threshold(i64::MAX);
    transport
        .send(&raw("Message 3"), Some(&envelope))
        .expect("Message 3");
    assert!(!stream.is_closed());
}

#[test]
fn testConnectionIsResetAfterServiceUnavailableGreeting() {
    let stream = DummyStream::new(Variant::FailGreeting);
    let transport = SmtpTransport::new(Some(stream.boxed()), None, None);

    let error = transport
        .start()
        .expect_err("The server is expected to reject the connection.");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert_eq!(421, error.code());

    assert!(
        stream.is_closed(),
        "The transport must disconnect after a service unavailable greeting."
    );
}

#[test]
fn testPingReconnectsWhenTheServerQueuedAnotherReply() {
    let stream = DummyStream::new(Variant::QueuedAfterPing);
    let envelope = envelope("sender@example.org", "recipient@example.org");

    let transport = SmtpTransport::new(Some(stream.boxed()), None, None);
    transport.set_ping_threshold(-1);
    transport
        .send(&raw("Message 1"), Some(&envelope))
        .expect("Message 1");
    transport
        .send(&raw("Message 2"), Some(&envelope))
        .expect("Message 2");

    assert_eq!(
        2,
        helo_count(&stream.get_commands()),
        "The transport must reconnect when the server queued another reply."
    );
}

#[test]
fn testSendDoesNotPingBelowThreshold() {
    let stream = DummyStream::default();
    let envelope = envelope("sender@example.org", "recipient@example.org");

    let transport = SmtpTransport::new(Some(stream.boxed()), None, None);
    transport
        .send(&raw("Message 1"), Some(&envelope))
        .expect("Message 1");
    transport
        .send(&raw("Message 2"), Some(&envelope))
        .expect("Message 2");
    transport
        .send(&raw("Message 3"), Some(&envelope))
        .expect("Message 3");

    assert!(!stream.has_command("NOOP\r\n"));
}

#[test]
fn testSendPingAfterTransportException() {
    let stream = DummyStream::default();
    let envelope = envelope("sender@example.org", "recipient@example.org");

    let transport = SmtpTransport::new(Some(stream.boxed()), None, None);
    transport
        .send(&raw("Message 1"), Some(&envelope))
        .expect("Message 1");
    stream.close();

    let error = transport
        .send(&raw("Message 2"), Some(&envelope))
        .expect_err("a TransportException");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert!(stream.is_closed());

    transport
        .send(&raw("Message 3"), Some(&envelope))
        .expect("Message 3");

    assert!(!stream.is_closed());
}

#[test]
fn testSendDoesPingAboveThreshold() {
    let stream = DummyStream::default();
    let envelope = envelope("sender@example.org", "recipient@example.org");

    let transport = SmtpTransport::new(Some(stream.boxed()), None, None);
    transport.set_ping_threshold(1);

    transport
        .send(&raw("Message 1"), Some(&envelope))
        .expect("Message 1");
    transport
        .send(&raw("Message 2"), Some(&envelope))
        .expect("Message 2");

    assert!(!stream.has_command("NOOP\r\n"));

    stream.clear_commands();
    std::thread::sleep(std::time::Duration::from_millis(1_500));

    transport
        .send(&raw("Message 3"), Some(&envelope))
        .expect("Message 3");
    assert!(stream.has_command("NOOP\r\n"));
}

#[test]
fn testSendInvalidMessage() {
    let stream = DummyStream::default();

    let transport = SmtpTransport::new(Some(stream.boxed()), None, None);
    transport.set_ping_threshold(1);

    let mut message = Email::new(None, None);
    message.to(["recipient@example.org"]).expect("to");
    message.from(["sender@example.org"]).expect("from");
    message.add_part(
        DataPart::new(
            Body::from(File::new("/does_not_exists", None)),
            None,
            None,
            None,
        )
        .expect("a DataPart"),
    );

    let error = transport
        .send(&SharedMessage::new(message), None)
        .expect_err(
            "Expected Symfony\\Component\\Mime\\Exception\\InvalidArgumentException to be thrown",
        );
    assert!(error.is_a("Symfony\\Component\\Mime\\Exception\\InvalidArgumentException"));
    assert!(
        error
            .message()
            .to_ascii_lowercase()
            .contains("path \"/does_not_exists\""),
        "{}",
        error.message()
    );

    assert!(!stream.has_command("\r\n.\r\n"));
    assert!(stream.is_closed());
}

#[test]
fn testWriteEncodedRecipientAndSenderAddresses() {
    let stream = DummyStream::default();

    let transport = SmtpTransport::new(Some(stream.boxed()), None, None);

    let mut message = Email::new(None, None);
    message.from(["sender@exämple.org"]).expect("from");
    message.add_to(["recipient@exämple.org"]).expect("to");
    message.add_to(["recipient2@example.org"]).expect("to");
    message.text(Some(Body::from(".")), "utf-8").expect("text");

    transport
        .send(&SharedMessage::new(message), None)
        .expect("sent");

    assert!(stream.has_command("MAIL FROM:<sender@xn--exmple-cua.org>\r\n"));
    assert!(stream.has_command("RCPT TO:<recipient@xn--exmple-cua.org>\r\n"));
    assert!(stream.has_command("RCPT TO:<recipient2@example.org>\r\n"));
}

#[rstest]
#[case::crlf("evil\r\nMAIL FROM:<injected@example.org>")]
#[case::cr_only("example.org\r")]
#[case::lf_only("example.org\n")]
#[case::nul_byte("example.org\x00")]
#[case::htab("example.org\t")]
#[case::del_0x7f("example.org\x7F")]
#[case::control_char_in_the_middle("exam\x01ple.org")]
fn testSetLocalDomainRejectsControlCharacters(#[case] domain: &str) {
    let transport = SmtpTransport::new(Some(DummyStream::default().boxed()), None, None);

    let error = transport.set_local_domain(domain).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException"));
    assert_eq!(
        "The local domain name must not contain control characters.",
        error.message()
    );
}

/// The mocked dispatcher: called twice, first with a `MessageEvent`, then
/// with a `SentMessageEvent` of the server's message id.
#[derive(Default)]
struct Dispatcher {
    calls: AtomicUsize,
}

impl EventDispatcherInterface for Dispatcher {
    fn dispatch(&self, event: &mut dyn EventObject, _: Option<&str>) -> Result<(), Throwable> {
        let calls = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
        let expected = match calls {
            1 => event.downcast_mut::<MessageEvent>().is_some(),
            2 => event
                .downcast_mut::<SentMessageEvent>()
                .is_some_and(|e| e.get_message().get_message_id() == Some("000501c4054c")),
            _ => false,
        };
        assert!(expected, "unexpected dispatch #{calls}");
        Ok(())
    }
}

#[test]
fn testMessageIdFromServerIsEmbeddedInSentMessageEvent() {
    let dispatcher = Arc::new(Dispatcher::default());
    let transport = SmtpTransport::new(
        Some(DummyStream::default().boxed()),
        Some(dispatcher.clone()),
        None,
    );

    let mut email = Email::new(None, None);
    email.from(["sender@example.com"]).expect("from");
    email.to(["recipient@example.com"]).expect("to");
    email.text(Some(Body::from(".")), "utf-8").expect("text");

    transport
        .send(&SharedMessage::new(email), None)
        .expect("sent");

    assert_eq!(2, dispatcher.calls.load(Ordering::SeqCst));
}

#[test]
fn testAssertResponseCodeNoCodes() {
    let error = assert_response_code(b"response", &[]).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\LogicException"));
}

#[test]
fn testAssertResponseCodeWithEmptyResponse() {
    let error = assert_response_code(b"", &[220]).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert_eq!(
        "Expected response code \"220\" but got empty code.",
        error.message()
    );
}

#[test]
fn testAssertResponseCodeWithNotValidCode() {
    let error = assert_response_code(b"550 Access Denied", &[220]).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert_eq!(
        "Expected response code \"220\" but got code \"550\", with message \"550 Access Denied\".",
        error.message()
    );
    assert_eq!(550, error.code());
}

#[test]
fn testStop() {
    let stream = DummyStream::default();
    let envelope = envelope("sender@example.org", "recipient@example.org");

    let transport = SmtpTransport::new(Some(stream.boxed()), None, None);
    transport
        .send(&raw("Message 1"), Some(&envelope))
        .expect("Message 1");
    assert!(!stream.is_closed());

    transport.stop().expect("stopped");
    assert!(stream.is_closed());
}
