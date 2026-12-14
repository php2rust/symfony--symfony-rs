//! Upstream: symfony/mailer Tests/Transport/TransportsTest.php

use symfony_mailer::SharedMessage;
use symfony_mailer::transport::{TransportInterface, Transports};
use symfony_mime::Message;
use symfony_mime::header::{HeaderBody, Headers};
use symfony_mime::part::{Part, TextPart};

use crate::support::{MockTransport, failure};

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
