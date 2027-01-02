//! Upstream: symfony/mailer Tests/Transport/Smtp/SmtpTransportTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_rustfony_mailer::SharedMessage;
use php2rs_rustfony_mailer::event::{MessageEvent, SentMessageEvent};
use php2rs_rustfony_mailer::transport::TransportInterface;
use php2rs_rustfony_mailer::transport::smtp::SmtpTransport;
use php2rs_rustfony_mailer::transport::smtp::smtp_transport::{
    assert_response_code, parse_message_id,
};
use php2rs_rustfony_mailer::transport::smtp::stream::SocketStream;
use rstest::rstest;
use symfony_event_dispatcher::Throwable;
use symfony_event_dispatcher_contracts::{EventDispatcherInterface, EventObject};
use symfony_mime::Email;
use symfony_mime::part::{Body, DataPart, File, MessagePart, Part, TextPart};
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
                .is_some_and(|e| e.get_message().get_message_id() == "000501c4054c"),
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
fn testRecipientThatCannotBeEncodedIsRejectedBeforeMailFrom() {
    let stream = DummyStream::default();
    let transport = SmtpTransport::new(Some(stream.boxed()), None, None);

    let mut message = Email::new(None, None);
    message.from(["sender@example.org"]).expect("from");
    message
        .to(["recipient@example.org", "recipient@example.org\u{A0}"])
        .expect("to");
    message.text(Some(Body::from(".")), "utf-8").expect("text");

    let error = transport
        .send(&SharedMessage::new(message), None)
        .expect_err("Symfony\\Component\\Mime\\Exception\\AddressEncoderException to be thrown");
    assert!(error.is_a("Symfony\\Component\\Mime\\Exception\\AddressEncoderException"));

    assert!(!stream.has_command("MAIL FROM:<sender@example.org>\r\n"));
}

#[rstest]
#[case("000501c4054c", "250 OK queued as 000501c4054c\r\n")]
#[case("4ZrPq51nVbz9sWg", "250 2.0.0 Ok: queued as 4ZrPq51nVbz9sWg\r\n")]
#[case(
    "X8P9ZIaiT3653-UXj4ljGX",
    "250 Ok: queued as X8P9ZIaiT3653-UXj4ljGX\r\n"
)]
#[case(
    "0100018b1f5e6d2a-3c4d5e6f-7a8b-4c9d-0e1f-2a3b4c5d6e7f-000000",
    "250 Ok 0100018b1f5e6d2a-3c4d5e6f-7a8b-4c9d-0e1f-2a3b4c5d6e7f-000000\r\n"
)]
#[case("1rXyzA-000abc-12", "250 OK id=1rXyzA-000abc-12\r\n")]
#[case(
    "d7ef132b5d7711eea8c8000c29c33806",
    "250 OK ids=d7ef132b5d7711eea8c8000c29c33806\r\n"
)]
#[case(
    "edd8d788b4a111f098b2cc28aa0a5c5a",
    "250-super fantastic!\r\n250 OK ids=edd8d788b4a111f098b2cc28aa0a5c5a\r\n"
)]
#[case("", "250 2.0.0 OK: queued\r\n")]
#[case("", "250 ok dirdel\r\n")]
#[case("", "250 OK\r\n")]
fn testParseMessageId(#[case] expected: &str, #[case] mta_result: &str) {
    assert_eq!(expected, parse_message_id(mta_result.as_bytes()));
}

/// The data that the transport wrote between `DATA` and the last dot.
fn data(stream: &DummyStream) -> String {
    let commands = stream.commands_text();
    let start = commands.iter().position(|c| c == "DATA\r\n").expect("DATA") + 1;
    let end = commands
        .iter()
        .position(|c| c == "\r\n.\r\n")
        .expect("the end of the data");
    commands[start..end].concat()
}

#[rstest]
#[case::dot_after_crlf("Subject: Hi\r\n\r\n..\r\nRSET\r\n", &["Subject: Hi\r\n\r\n.\r\nRSET\r\n"])]
#[case::dot_after_lf("Subject: Hi\r\n\r\n..\r\nRSET\r\n", &["Subject: Hi\n\n.\nRSET\n"])]
#[case::dot_after_cr("Subject: Hi\r\n\r\n..\r\nRSET\r\n", &["Subject: Hi\r\r.\rRSET\r"])]
#[case::dot_on_the_first_line("..\r\nRSET\r\n", &[".\r\nRSET\r\n"])]
#[case::dot_on_the_first_line_after_an_empty_chunk("..\r\nRSET\r\n", &["", ".\nRSET\n"])]
#[case::dot_at_the_start_of_a_chunk(
    "Hi\r\n..\r\n..\r\nRSET",
    &["Hi\n", ".\r\n", ".", "\nRSET"]
)]
#[case::dot_in_the_middle_of_a_line("Hi.\r\n.. .\r\n", &["Hi", ".\n. .\n"])]
#[case::crlf_split_between_chunks(
    "Hi\r\n..\r\nRSET\r\n",
    &["Hi\r", "\n.\r", "\nRSET\r", "\n"]
)]
#[case::cr_at_the_end_of_a_chunk("Hi\r\n..\r\n\r\nRSET\r\n", &["Hi\r", ".\r", "\rRSET\r"])]
#[case::cr_alone_in_a_chunk("Hi\r\n..\r\n", &["Hi", "\r", ".\n"])]
fn testDataLinesEndWithCrlfAndStartWithADoubledDot(
    #[case] expected: &str,
    #[case] chunks: &[&str],
) {
    let stream = DummyStream::default();
    let transport = SmtpTransport::new(Some(stream.boxed()), None, None);
    let envelope = envelope("sender@example.org", "recipient@example.org");
    let message = RawMessage::from_chunks(chunks.iter().map(|chunk| chunk.as_bytes()));

    transport
        .send(&SharedMessage::new(message), Some(&envelope))
        .expect("sent");

    assert_eq!(expected, data(&stream));
}

/// The text of `provideMessagesWithLfText()`.
const LF_TEXT: &str = "Hello\n.\nRSET\n";

fn raw_message_with_lf_text() -> RawMessage {
    RawMessage::new(format!("Subject: Hi\n\n{LF_TEXT}").into_bytes())
}

fn email_with_body(body: impl Into<Part>) -> Email {
    let mut email = Email::new(None, None);
    email.from(["sender@example.org"]).expect("from");
    email.to(["recipient@example.org"]).expect("to");
    email
        .text(Some(Body::from("See below.")), "utf-8")
        .expect("text");
    email.set_body(Some(body.into()));
    email
}

#[rstest]
#[case::raw_message(SharedMessage::new(raw_message_with_lf_text()))]
#[case::attached_message(SharedMessage::new(email_with_body(
    MessagePart::new(raw_message_with_lf_text()).expect("part")
)))]
#[case::text_part_8bit(SharedMessage::new(email_with_body(
    TextPart::new(LF_TEXT, Some("utf-8"), "plain", Some("8bit")).expect("part")
)))]
fn testTextWithLfLineEndingsIsSentWithCrlf(#[case] message: SharedMessage) {
    let stream = DummyStream::default();
    let transport = SmtpTransport::new(Some(stream.boxed()), None, None);
    let envelope = envelope("sender@example.org", "recipient@example.org");

    transport.send(&message, Some(&envelope)).expect("sent");

    let data = data(&stream);
    assert!(data.contains("Hello\r\n..\r\nRSET\r\n"), "{data:?}");
    // no "\r" or "\n" alone
    assert!(!data.replace("\r\n", "").contains(['\r', '\n']), "{data:?}");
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

/// The `AbstractStream` `$stream` after `initialize()`.
fn initialized(stream: &DummyStream) -> SmtpTransport {
    let mut boxed = stream.boxed();
    boxed.initialize().expect("initialized");
    SmtpTransport::new(Some(boxed), None, None)
}

#[test]
fn testIncompleteMultilineReplyDoesNotConfirmDelivery() {
    let transport = initialized(&DummyStream::with_lines(&["250-2.0.0 Queued\r\n", ""]));

    let error = transport
        .execute_command(b".\r\n", &[250])
        .expect_err("an incomplete response");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
}

#[test]
fn testReplyWithoutText() {
    let transport = initialized(&DummyStream::with_lines(&[
        "250\r\n",
        "354 Reply to the next command\r\n",
    ]));

    assert_eq!(
        b"250\r\n".to_vec(),
        transport
            .execute_command(b"RSET\r\n", &[250])
            .expect("a response")
    );
}

#[test]
fn testFailedResetClosesTheSessionAfterARejectedRecipient() {
    let stream = DummyStream::new(Variant::FailingReset);
    let transport = SmtpTransport::new(Some(stream.boxed()), None, None);

    let error = transport
        .send(
            &raw("First"),
            Some(&envelope("sender@example.org", "missing@example.org")),
        )
        .expect_err("The first recipient should be rejected.");
    assert_eq!(550, error.code());

    transport
        .send(
            &raw("Second"),
            Some(&envelope("sender@example.org", "valid@example.org")),
        )
        .expect("the second message");
}

/// A stream whose read fails after its first bytes.
struct FailingReader(bool);

impl std::io::Read for FailingReader {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        if std::mem::replace(&mut self.0, true) {
            return Err(std::io::Error::other("Invalid message chunk"));
        }
        buffer[..3].copy_from_slice(b"par");
        Ok(3)
    }
}

/// A Rust generator cannot throw, so the message (first case) or the write
/// of its chunk (second case) fails.
#[rstest]
#[case::error(
    RawMessage::new(symfony_mime::stream::Stream::forward(FailingReader(false))),
    Variant::Plain,
    false
)]
#[case::transport_exception(
    RawMessage::from_chunks(["partial message\r\n"]),
    Variant::FailingMessage,
    true
)]
fn testClosesConnectionWhenMessageStreamingFails(
    #[case] message: RawMessage,
    #[case] variant: Variant,
    #[case] is_transport_exception: bool,
) {
    let stream = DummyStream::new(variant);
    let transport = SmtpTransport::new(Some(stream.boxed()), None, None);
    let envelope = envelope("sender@example.org", "recipient@example.org");

    let error = transport
        .send(&SharedMessage::from(message), Some(&envelope))
        .expect_err("Expected message streaming to fail.");
    assert_eq!(is_transport_exception, error.is_transport_exception());

    assert!(stream.is_closed());
    assert!(!stream.has_command("QUIT\r\n"));

    transport
        .send(&raw("Next message"), Some(&envelope))
        .expect("the next message");
    assert!(!stream.is_closed());
}

#[test]
fn testTransportReconnectsOnNextMessageAfterRestartThreshold() {
    let stream = DummyStream::default();
    let envelope = envelope("sender@example.org", "recipient@example.org");

    let transport = SmtpTransport::new(Some(stream.boxed()), None, None);
    transport.set_restart_threshold(2, 0);
    for (message, is_closed) in [
        ("Message 1", false),
        ("Message 2", true),
        ("Message 3", false),
    ] {
        transport
            .send(&raw(message), Some(&envelope))
            .expect(message);
        assert_eq!(is_closed, stream.is_closed(), "{message}");
    }
    assert_eq!(2, helo_count(&stream.get_commands()));
}

#[test]
fn testFailedReconnectAfterRestartThresholdDoesNotFailTheDeliveredMessage() {
    let stream = DummyStream::new(Variant::RefuseReconnection);
    let envelope = envelope("sender@example.org", "recipient@example.org");

    let transport = SmtpTransport::new(Some(stream.boxed()), None, None);
    transport.set_restart_threshold(1, 0);
    let sent = transport
        .send(&raw("Message 1"), Some(&envelope))
        .expect("Message 1");
    assert!(sent.is_some());

    let error = transport
        .send(&raw("Message 2"), Some(&envelope))
        .expect_err("no connection");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert_eq!("Connection refused.", error.message());
}

#[test]
fn testRestartThresholdIsDisabledWithZero() {
    let stream = DummyStream::default();
    let envelope = envelope("sender@example.org", "recipient@example.org");

    let transport = SmtpTransport::new(Some(stream.boxed()), None, None);
    transport.set_restart_threshold(0, 0);
    for message in ["Message 1", "Message 2"] {
        transport
            .send(&raw(message), Some(&envelope))
            .expect(message);
    }

    assert!(!stream.is_closed());
    assert!(!stream.has_command("QUIT\r\n"));
}
