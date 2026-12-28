//! Port of Symfony\Component\Notifier\Bridge\FakeChat\FakeChatLoggerTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/fake-chat-notifier FakeChatLoggerTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{ChatMessage, MessageInterface, SentMessage, SharedMessage};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "default";

/// `final class FakeChatLoggerTransport extends AbstractTransport`.
pub struct FakeChatLoggerTransport {
    base: AbstractTransport,
    #[expect(
        dead_code,
        reason = "AbstractTransport's $client: this transport only logs"
    )]
    client: SharedHttpClient,
    logger: Arc<dyn LoggerInterface>,
}

impl std::fmt::Debug for FakeChatLoggerTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FakeChatLoggerTransport")
            .finish_non_exhaustive()
    }
}

impl FakeChatLoggerTransport {
    /// `FakeChatLoggerTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\FakeChat\\FakeChatLoggerTransport";

    /// `new FakeChatLoggerTransport($logger, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        logger: Arc<dyn LoggerInterface>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            logger,
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("fakechat+logger://{}", self.get_endpoint())
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        message.downcast_ref::<ChatMessage>().is_some()
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        if !Self::supports_message(message.as_ref()) {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                ChatMessage::CLASS,
                message.class(),
            ));
        }

        let subject = message.recipient_id().map_or_else(
            || "New Chat message without specified recipient!".to_owned(),
            |recipient_id| format!("New Chat message for recipient: {recipient_id}"),
        );

        self.logger
            .info(&format!("{subject}: {}", message.subject()), Vec::new());

        Ok(SentMessage::new(
            message.clone(),
            self.dsn_string(),
            php2rs_compatibility_tools::value::PhpArray::new(),
        ))
    }
}

symfony_notifier::abstract_transport!(FakeChatLoggerTransport);
