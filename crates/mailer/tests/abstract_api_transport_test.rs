//! Port of Symfony\Component\Mailer\Tests\Transport\AbstractApiTransportTest.php.
//!
//! The anonymous `AbstractApiTransport` subclass is [`TestApiTransport`].
//!
//! Upstream: symfony/mailer Tests/Transport/AbstractApiTransportTest.php

use std::fmt;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_mailer::exception::Class;
use php2rs_rustfony_mailer::transport::{
    AbstractApiTransport, NullTransport, RoundRobinTransport, TransportInterface,
};
use php2rs_rustfony_mailer::{Envelope, EnvelopeRef, Error, Result, SentMessage, SharedMessage};
use rstest::rstest;
use symfony_http_client::MockHttpClient;
use symfony_http_client::exception::Exception;
use symfony_http_client::mock_http_client::ResponseFactory;
use symfony_mime::part::Body;
use symfony_mime::raw_message::RawMessage;
use symfony_mime::stream::Stream;
use symfony_mime::{Address, Email, Message};

use crate::support::{address, email, envelope};

/// `new class(new MockHttpClient()) extends AbstractApiTransport`.
struct TestApiTransport {
    api: AbstractApiTransport,
}

impl TestApiTransport {
    /// `$transport::class` of the anonymous class.
    const CLASS: &'static str =
        "Symfony\\Component\\Mailer\\Transport\\AbstractApiTransport@anonymous";
}

impl fmt::Display for TestApiTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("api://test")
    }
}

impl TransportInterface for TestApiTransport {
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        self.api.send(
            &self.to_string(),
            Self::CLASS,
            message,
            envelope,
            |_, _, _| panic!("This method should never be called."),
        )
    }
}

/// What `doSendApi()` of the anonymous transports gets.
type Sent = (Email, EnvelopeRef);

/// The anonymous transport that keeps the e-mail and the envelope.
struct KeepingTransport {
    api: AbstractApiTransport,
    sent: Mutex<Option<Sent>>,
}

impl KeepingTransport {
    fn new(factory: ResponseFactory) -> Self {
        let client = Arc::new(MockHttpClient::new(factory, None));
        Self {
            api: AbstractApiTransport::new(Some(client), None, None).expect("transport"),
            sent: Mutex::new(None),
        }
    }

    fn sent(&self) -> Sent {
        self.sent
            .lock()
            .expect("not poisoned")
            .clone()
            .expect("doSendApi() was called")
    }
}

impl fmt::Display for KeepingTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("api://test")
    }
}

impl TransportInterface for KeepingTransport {
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        self.api.send(
            &self.to_string(),
            TestApiTransport::CLASS,
            message,
            envelope,
            |_, email, envelope| {
                *self.sent.lock().expect("not poisoned") = Some((email, envelope));
                self.api
                    .http
                    .client()
                    .request("POST", b"https://example.org/", PhpArray::new())
                    .map_err(|error| Error::from_throwable(Box::new(error)))
            },
        )
    }
}

fn texts(addresses: &[Address]) -> Vec<String> {
    addresses
        .iter()
        .map(|address| String::from_utf8_lossy(address.get_address()).into_owned())
        .collect()
}

#[test]
fn testFailoverWhenRequestThrowsBeforeReturningAResponse() {
    let api = KeepingTransport::new(ResponseFactory::callback(|_, _, _| {
        Err(Exception::transport("Connection failed"))
    }));
    let transport = RoundRobinTransport::failover(
        vec![Arc::new(api), Arc::new(NullTransport::new(None, None))],
        None,
        None,
    )
    .expect("transport");

    let message = email("a@example.org", "b@example.org", "Alert");
    let sent = transport
        .send(&SharedMessage::from(message), None)
        .expect("sent");
    assert!(sent.is_some());
}

#[rstest]
#[case::envelope_redirected_to_another_recipient(
    &["dev@example.com"], &[], &[], &["dev@example.com"]
)]
#[case::envelope_with_all_the_recipients(
    &["alice@example.com"],
    &["Carol@example.com", "erin@example.com"],
    &["dave@example.com"],
    &["alice@example.com", "Carol@example.com", "erin@example.com", "dave@example.com"]
)]
#[case::envelope_with_some_of_the_recipients(
    &["alice@example.com"], &["erin@example.com"], &[], &["alice@example.com", "erin@example.com"]
)]
#[case::envelope_recipient_in_another_case(
    &["alice@example.com", "carol@example.com"],
    &["erin@example.com"],
    &["dave@example.com"],
    &["alice@example.com", "carol@example.com", "erin@example.com", "dave@example.com"]
)]
fn testCcAndBccNotInTheEnvelopeAreNotSent(
    #[case] to: &[&str],
    #[case] cc: &[&str],
    #[case] bcc: &[&str],
    #[case] envelope_recipients: &[&str],
) {
    let mut message = email("app@example.com", "alice@example.com", "content");
    message
        .cc(["Carol@example.com", "erin@example.com"])
        .expect("cc");
    message.bcc(["dave@example.com"]).expect("bcc");
    let envelope = Envelope::new(
        address("bounces@example.com"),
        envelope_recipients.iter().map(|r| address(r)).collect(),
    )
    .expect("envelope");
    let transport = KeepingTransport::new(ResponseFactory::None);

    let sent_message = transport
        .send(
            &SharedMessage::from(message),
            Some(&EnvelopeRef::new(envelope)),
        )
        .expect("sent")
        .expect("a message");

    let (sent, envelope) = transport.sent();
    assert_eq!(
        to,
        texts(&AbstractApiTransport::get_recipients(&sent, &envelope))
    );
    assert_eq!(cc, texts(&sent.get_cc()));
    assert_eq!(bcc, texts(&sent.get_bcc()));
    // the original message, read later by listeners and the profiler, is left untouched
    let original = sent_message
        .get_original_message()
        .with_email_mut(|email| (email.get_cc().len(), email.get_bcc().len()));
    assert_eq!(Some((2, 1)), original);
}

fn body(text: &str, is_resource: bool) -> Body {
    if is_resource {
        Body::Stream(Stream::memory(text))
    } else {
        Body::from(text)
    }
}

fn is_stream(body: Option<&Body>) -> bool {
    matches!(body, Some(Body::Stream(_)))
}

#[rstest]
#[case::text_and_html_resources(true, true)]
#[case::text_resource(true, false)]
#[case::html_resource(false, true)]
#[case::strings(false, false)]
fn testBodiesFromResourcesAreReadBeforeTheyAreSentToApi(
    #[case] is_text_resource: bool,
    #[case] is_html_resource: bool,
) {
    let mut message = email("app@example.com", "alice@example.com", "");
    message
        .text(Some(body("text content", is_text_resource)), "iso-8859-1")
        .expect("text");
    message
        .html(
            Some(body("<p>html content</p>", is_html_resource)),
            "iso-8859-2",
        )
        .expect("html");
    let message = SharedMessage::from(message);
    let transport = KeepingTransport::new(ResponseFactory::None);

    for _ in 0..2 {
        let sent_message = transport
            .send(&message, None)
            .expect("sent")
            .expect("a message");
        let (sent, _) = transport.sent();
        assert!(
            matches!(sent.get_text_body(), Some(Body::String(text)) if text == b"text content")
        );
        assert_eq!(Some("iso-8859-1"), sent.get_text_charset());
        assert!(
            matches!(sent.get_html_body(), Some(Body::String(html)) if html == b"<p>html content</p>")
        );
        assert_eq!(Some("iso-8859-2"), sent.get_html_charset());
        let original = sent_message.get_original_message().with_email_mut(|email| {
            (
                is_stream(email.get_text_body()),
                is_stream(email.get_html_body()),
            )
        });
        assert_eq!(Some((is_text_resource, is_html_resource)), original);

        message.lock().to_string().expect("the message");
    }
}

/// Upstream throws a `LogicException` for the second message, because the
/// pipe is at its end; a stream of this port keeps its bytes.
#[test]
fn testBodyFromNonSeekableResourceIsNotSentEmpty() {
    let mut message = email("app@example.com", "alice@example.com", "");
    message
        .text(
            Some(Body::Stream(Stream::forward(&b"content\n"[..]))),
            "utf-8",
        )
        .expect("text");
    let message = SharedMessage::from(message);
    let transport = KeepingTransport::new(ResponseFactory::None);

    for _ in 0..2 {
        transport.send(&message, None).expect("sent");
        let (sent, _) = transport.sent();
        assert!(matches!(sent.get_text_body(), Some(Body::String(text)) if text == b"content\n"));
    }
}

/// The e-mail of a case of testFromIsPreferredOverReturnPathAsSender.
fn from_email(from: &[Address], sender: Option<&Address>, return_path: Option<&Address>) -> Email {
    let mut email = Email::new(None, None);
    if !from.is_empty() {
        email.from(from.to_vec()).expect("from");
    }
    if let Some(sender) = sender {
        email.sender(sender.clone()).expect("sender");
    }
    if let Some(return_path) = return_path {
        email.return_path(return_path.clone()).expect("return path");
    }
    email
        .to([Address::new("alice@example.com", "Alice").expect("address")])
        .expect("to");
    email
        .text(Some(Body::from("content")), "utf-8")
        .expect("text");
    email
}

fn app() -> Address {
    Address::new("app@example.com", "App").expect("address")
}

/// How a case gives the envelope.
enum EnvelopeArgument {
    Null,
    /// `new Envelope($bounces, ['alice@example.com'])`.
    Explicit,
    /// `Envelope::create($email)` with the sender set.
    CreatedWithSender,
}

#[rstest]
#[case::from(
    "\"App\" <app@example.com>", "\"App\" <app@example.com>",
    from_email(&[app()], None, None), EnvelopeArgument::Null
)]
#[case::from_and_return_path(
    "\"App\" <app@example.com>", "bounces@example.com",
    from_email(&[app(), address("other@example.com")], None, Some(&address("bounces@example.com"))),
    EnvelopeArgument::Null
)]
#[case::from_with_a_non_ascii_local_part_and_return_path(
    "bounces@example.com", "bounces@example.com",
    from_email(&[address("dømi@example.com")], None, Some(&address("bounces@example.com"))),
    EnvelopeArgument::Null
)]
#[case::sender(
    "sender@example.com", "sender@example.com",
    from_email(&[], Some(&address("sender@example.com")), Some(&address("bounces@example.com"))),
    EnvelopeArgument::Null
)]
#[case::sender_with_the_address_of_return_path(
    "bounces@example.com", "bounces@example.com",
    {
        let bounces = address("bounces@example.com");
        from_email(&[app()], Some(&bounces), Some(&bounces))
    },
    EnvelopeArgument::Null
)]
#[case::explicit_envelope(
    "bounces@example.com", "bounces@example.com",
    from_email(&[app()], None, Some(&address("bounces@example.com"))),
    EnvelopeArgument::Explicit
)]
#[case::sender_set_on_the_envelope_created_from_the_email(
    "bounces@example.com", "bounces@example.com",
    from_email(&[app()], None, Some(&address("bounces@example.com"))),
    EnvelopeArgument::CreatedWithSender
)]
fn testFromIsPreferredOverReturnPathAsSender(
    #[case] expected: &str,
    #[case] expected_in_sent_message: &str,
    #[case] email: Email,
    #[case] envelope: EnvelopeArgument,
) {
    let message = SharedMessage::from(email);
    let envelope = match envelope {
        EnvelopeArgument::Null => None,
        EnvelopeArgument::Explicit => Some(
            Envelope::new(
                address("bounces@example.com"),
                vec![address("alice@example.com")],
            )
            .expect("envelope"),
        ),
        EnvelopeArgument::CreatedWithSender => {
            let mut envelope = Envelope::create(&message).expect("envelope");
            envelope
                .set_sender(address("bounces@example.com"))
                .expect("sender");
            Some(envelope)
        }
    };
    let transport = KeepingTransport::new(ResponseFactory::None);

    let sent_message = transport
        .send(&message, envelope.map(EnvelopeRef::new).as_ref())
        .expect("sent")
        .expect("a message");

    let sender = |envelope: &EnvelopeRef| {
        let sender = envelope.lock().get_sender().expect("a sender");
        String::from_utf8(sender.to_string().expect("text")).expect("UTF-8")
    };
    let (_, envelope) = transport.sent();
    assert_eq!(expected, sender(&envelope));
    assert_eq!(
        expected_in_sent_message,
        sender(sent_message.get_envelope())
    );
    // both can be one envelope, so each lock ends before the next
    let recipients = |envelope: &EnvelopeRef| texts(&envelope.lock().get_recipients());
    let expected_recipients = recipients(sent_message.get_envelope());
    assert_eq!(expected_recipients, recipients(&envelope));
}

#[test]
fn testSendThrowsWhenTheOriginalMessageIsNotAMimeMessage() {
    let transport = TestApiTransport {
        api: AbstractApiTransport::new(
            Some(Arc::new(MockHttpClient::new(ResponseFactory::None, None))),
            None,
            None,
        )
        .expect("transport"),
    };

    let error = transport
        .send(
            &SharedMessage::new(RawMessage::new("Raw email content")),
            Some(&envelope("fabien@symfony.com", "helene@symfony.com")),
        )
        .expect_err("a RuntimeException");

    assert_eq!(&Class::Runtime, error.class());
    assert_eq!(
        format!(
            "Unable to send message with the \"{}\" transport: the message must be an instance of \"{}\" (got \"{}\"). An API transport builds its payload from the message fields; use an SMTP transport to send a raw message.",
            TestApiTransport::CLASS,
            Message::CLASS,
            RawMessage::CLASS
        ),
        error.message()
    );
}

#[rstest]
#[case::envelope_created_from_the_email(
    &["\"Alice\" <alice@example.com>", "bob@example.com"],
    None
)]
#[case::envelope_with_the_recipients_of_the_email(
    &["bob@example.com", "alice@example.com"],
    Some(&["dave@example.com", "carol@example.com", "bob@example.com", "alice@example.com"][..])
)]
#[case::envelope_with_other_recipients(
    &["staging@example.com"],
    Some(&["staging@example.com", "dave@example.com"][..])
)]
fn testGetRecipientsExcludesCcAndBcc(
    #[case] expected: &[&str],
    #[case] envelope_recipients: Option<&[&str]>,
) {
    let mut email = Email::new(None, None);
    email
        .to([
            Address::new("alice@example.com", "Alice").expect("address"),
            address("bob@example.com"),
        ])
        .expect("to");
    email.cc(["carol@example.com"]).expect("cc");
    email
        .bcc(["dave@example.com", "bob@example.com"])
        .expect("bcc");

    let envelope = match envelope_recipients {
        None => Envelope::create(&SharedMessage::new(email.clone())),
        Some(recipients) => Envelope::new(
            address("bounces@example.com"),
            recipients.iter().map(|r| address(r)).collect(),
        ),
    }
    .expect("envelope");

    let recipients = AbstractApiTransport::get_recipients(&email, &EnvelopeRef::new(envelope));
    assert_eq!(
        expected,
        recipients
            .iter()
            .map(|a| String::from_utf8(a.to_string().expect("address")).expect("UTF-8"))
            .collect::<Vec<_>>()
    );
}
