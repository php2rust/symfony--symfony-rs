//! Port of Symfony\Component\Notifier\Bridge\FakeSms\FakeSmsLoggerTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/fake-sms-notifier FakeSmsLoggerTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "default";

/// `final class FakeSmsLoggerTransport extends AbstractTransport`.
pub struct FakeSmsLoggerTransport {
    base: AbstractTransport,
    #[expect(
        dead_code,
        reason = "AbstractTransport's $client: this transport only logs"
    )]
    client: SharedHttpClient,
    logger: Arc<dyn LoggerInterface>,
}

impl std::fmt::Debug for FakeSmsLoggerTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FakeSmsLoggerTransport")
            .finish_non_exhaustive()
    }
}

impl FakeSmsLoggerTransport {
    /// `FakeSmsLoggerTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\FakeSms\\FakeSmsLoggerTransport";

    /// `new FakeSmsLoggerTransport($logger, $client, $dispatcher)`.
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
        format!("fakesms+logger://{}", self.get_endpoint())
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        message.downcast_ref::<SmsMessage>().is_some()
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(sms) = message.downcast_ref::<SmsMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                SmsMessage::CLASS,
                message.class(),
            ));
        };

        self.logger.info(
            &format!("New SMS on phone number: {}", sms.get_phone()),
            Vec::new(),
        );

        Ok(SentMessage::new(
            message.clone(),
            self.dsn_string(),
            php2rs_compatibility_tools::value::PhpArray::new(),
        ))
    }
}

symfony_notifier::abstract_transport!(FakeSmsLoggerTransport);
