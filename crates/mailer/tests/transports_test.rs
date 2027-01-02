//! Upstream: symfony/mailer Tests/Transport/TransportsTest.php

use std::sync::Arc;

use php2rs_rustfony_mailer::SharedMessage;
use php2rs_rustfony_mailer::transport::smtp::SmtpTransport;
use php2rs_rustfony_mailer::transport::{
    RoundRobinTransport, SharedTransport, TransportInterface, Transports,
};
use symfony_mime::Message;
use symfony_mime::header::{HeaderBody, Headers};
use symfony_mime::part::{Part, TextPart};
use symfony_mime::raw_message::RawMessage;

use crate::smtp::dummy_stream::DummyStream;
use crate::support::{MockTransport, envelope, failure, interactive_sendmail};

fn message(transport: Option<&str>) -> SharedMessage {
    let mut headers = Headers::default();
    if let Some(transport) = transport {
        headers
            .add_text_header("X-Transport", transport)
            .expect("header");
    }
    let body = TextPart::new("...", None, "plain", None).expect("text part");
    SharedMessage::from(Message::new(Some(headers), Some(Part::Text(body))))
}

#[test]
fn testDefaultTransport() {
    let foo = MockTransport::new("foo");
    let bar = MockTransport::new("bar");
    let transport = Transports::new([
        ("foo".to_owned(), foo.shared()),
        ("bar".to_owned(), bar.shared()),
    ])
    .expect("transports");

    transport.send(&message(None), None).expect("sent");
    assert_eq!((1, 0), (foo.calls(), bar.calls()));
}

#[test]
fn testOverrideTransport() {
    let foo = MockTransport::new("foo");
    let bar = MockTransport::new("bar");
    let transport = Transports::new([
        ("foo".to_owned(), foo.shared()),
        ("bar".to_owned(), bar.shared()),
    ])
    .expect("transports");

    transport.send(&message(Some("bar")), None).expect("sent");
    assert_eq!((0, 1), (foo.calls(), bar.calls()));
}

#[test]
fn testTransportDoesNotExist() {
    let transport = Transports::new([
        (
            "foo".to_owned(),
            MockTransport::new("dummy://local").shared(),
        ),
        (
            "bar".to_owned(),
            MockTransport::new("dummy://local").shared(),
        ),
    ])
    .expect("transports");

    let error = transport
        .send(&message(Some("foobar")), None)
        .expect_err("no such transport");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException"));
    assert_eq!(
        "The \"foobar\" transport does not exist (available transports: \"foo\", \"bar\").",
        error.message()
    );
}

#[test]
fn testTransportRestoredAfterFailure() {
    let foo = MockTransport::with("foo", vec![failure()]);
    let transport = Transports::new([("foo".to_owned(), foo.shared())]).expect("transports");

    let email = message(Some("foo"));
    let error = transport
        .send(&email, None)
        .expect_err("the transport fails");
    assert_eq!("", error.message());
    let header = email
        .with_headers(|headers| headers.get_header_body("X-Transport"))
        .flatten();
    assert!(matches!(header, Some(HeaderBody::Text(text)) if text == b"foo"));
}

#[test]
fn testCloseStopsTheTransportsThatHoldAConnection() {
    let smtp_stream = DummyStream::default();
    let round_robin_stream = DummyStream::default();
    let sendmail_stream = DummyStream::default();
    let started = |stream: &DummyStream| {
        let transport = SmtpTransport::new(Some(stream.boxed()), None, None);
        transport.start().expect("started");
        Arc::new(transport)
    };
    let sendmail = interactive_sendmail(&sendmail_stream);
    let envelope = envelope("sender@example.org", "recipient@example.org");
    let message = SharedMessage::from(RawMessage::new("Message"));
    sendmail.send(&message, Some(&envelope)).expect("sent");
    let transports = Transports::new([
        ("smtp".to_owned(), started(&smtp_stream) as SharedTransport),
        (
            "roundrobin".to_owned(),
            Arc::new(
                RoundRobinTransport::new(vec![started(&round_robin_stream)], None, None)
                    .expect("transport"),
            ),
        ),
        ("sendmail".to_owned(), Arc::new(sendmail)),
        ("dummy".to_owned(), MockTransport::new("dummy").shared()),
    ])
    .expect("transports");
    assert!(!smtp_stream.is_closed());

    transports.close().expect("closed");

    assert!(smtp_stream.is_closed());
    assert!(round_robin_stream.is_closed());
    assert!(sendmail_stream.is_closed());

    transports.send(&message, Some(&envelope)).expect("sent");
    assert!(!smtp_stream.is_closed());
}

#[test]
fn testRetryWithUnknownTransportDoesNotUseTheDefault() {
    let default = MockTransport::new("default");
    let transport =
        Transports::new([("default".to_owned(), default.shared())]).expect("transports");
    let email = message(Some("missing"));

    for _ in 0..2 {
        let error = transport.send(&email, None).expect_err("no such transport");
        assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException"));
    }
    assert_eq!(0, default.calls());
}
