//! Port of Symfony\Component\Mailer\Tests\Transport\AbstractApiTransportTest.php.
//!
//! The anonymous `AbstractApiTransport` subclass is [`TestApiTransport`].
//!
//! Upstream: symfony/mailer Tests/Transport/AbstractApiTransportTest.php

use std::fmt;
use std::sync::Arc;

use php2rs_rustfony_mailer::exception::Class;
use php2rs_rustfony_mailer::transport::{AbstractApiTransport, TransportInterface};
use php2rs_rustfony_mailer::{Envelope, EnvelopeRef, Result, SentMessage, SharedMessage};
use rstest::rstest;
use symfony_http_client::MockHttpClient;
use symfony_http_client::mock_http_client::ResponseFactory;
use symfony_mime::raw_message::RawMessage;
use symfony_mime::{Address, Email, Message};

use crate::support::{address, envelope};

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
