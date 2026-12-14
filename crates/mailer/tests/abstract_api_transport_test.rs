//! Port of Symfony\Component\Mailer\Tests\Transport\AbstractApiTransportTest.php.
//!
//! The anonymous `AbstractApiTransport` subclass is [`TestApiTransport`].
//!
//! Upstream: symfony/mailer Tests/Transport/AbstractApiTransportTest.php

use std::fmt;
use std::sync::Arc;

use symfony_http_client::MockHttpClient;
use symfony_http_client::mock_http_client::ResponseFactory;
use symfony_mailer::exception::Class;
use symfony_mailer::transport::{AbstractApiTransport, TransportInterface};
use symfony_mailer::{EnvelopeRef, Result, SentMessage, SharedMessage};
use symfony_mime::Message;
use symfony_mime::raw_message::RawMessage;

use crate::support::envelope;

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
