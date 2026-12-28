//! Port of Symfony\Component\Notifier\Bridge\FakeSms\FakeSmsEmailTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/fake-sms-notifier FakeSmsEmailTransport.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::MailerInterface;
use symfony_mime::email::Email;
use symfony_mime::part::Body;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "default";

/// `final class FakeSmsEmailTransport extends AbstractTransport`.
pub struct FakeSmsEmailTransport {
    base: AbstractTransport,
    #[expect(
        dead_code,
        reason = "AbstractTransport's $client: this transport sends e-mails"
    )]
    client: SharedHttpClient,
    mailer: Arc<dyn MailerInterface>,
    to: String,
    from: String,
}

impl std::fmt::Debug for FakeSmsEmailTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FakeSmsEmailTransport")
            .field("to", &self.to)
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl FakeSmsEmailTransport {
    /// `FakeSmsEmailTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\FakeSms\\FakeSmsEmailTransport";

    /// `new FakeSmsEmailTransport($mailer, $to, $from, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        mailer: Arc<dyn MailerInterface>,
        to: &str,
        from: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            mailer,
            to: to.to_owned(),
            from: from.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "fakesms+email://{}?to={}&from={}",
            self.get_endpoint(),
            self.to,
            self.from
        )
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

        let content = message.subject().into_bytes();
        let mut email = Email::new(None, None);
        email
            .from([self.from.as_str()])
            .and_then(|email| email.to([self.to.as_str()]))
            .and_then(|email| {
                email.subject(format!("New SMS on phone number: {}", sms.get_phone()))
            })
            .and_then(|email| email.html(Some(Body::String(content.clone())), "utf-8"))
            .and_then(|email| email.text(Some(Body::String(content)), "utf-8"))
            .map_err(|error| Error::from_throwable(Box::new(error)))?;

        let transport_name = self.get_endpoint();
        if "default" != transport_name {
            email
                .get_headers_mut()
                .add_text_header("X-Transport", &transport_name)
                .map_err(|error| Error::from_throwable(Box::new(error)))?;
        }

        self.mailer
            .send(&symfony_mailer::SharedMessage::new(email), None)
            .map_err(|error| Error::from_throwable(Box::new(error)))?;

        Ok(SentMessage::new(
            message.clone(),
            self.dsn_string(),
            php2rs_compatibility_tools::value::PhpArray::new(),
        ))
    }
}

symfony_notifier::abstract_transport!(FakeSmsEmailTransport);
