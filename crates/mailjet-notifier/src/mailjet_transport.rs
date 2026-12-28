//! Port of Symfony\Component\Notifier\Bridge\Mailjet\MailjetTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailjet-notifier MailjetTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, get, request, status_code, text, to_array,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "api.mailjet.com";

/// `final class MailjetTransport extends AbstractTransport`.
pub struct MailjetTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    auth_token: String,
    from: String,
}

impl std::fmt::Debug for MailjetTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MailjetTransport")
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl MailjetTransport {
    /// `MailjetTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Mailjet\\MailjetTransport";

    /// `new MailjetTransport($authToken, $from, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        auth_token: &str,
        from: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            auth_token: auth_token.to_owned(),
            from: from.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("mailjet://{}@{}", self.from, self.get_endpoint())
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

        let endpoint = format!(
            "{}://{}/v4/sms-send",
            self.base.http_scheme(),
            self.get_endpoint()
        );

        let message_from = sms.get_from();
        let from = if message_from.is_empty() {
            self.from.clone()
        } else {
            message_from
        };
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("auth_bearer", Value::from(self.auth_token.as_str())),
                (
                    "json",
                    Value::Array(array([
                        ("From", Value::from(from)),
                        ("To", Value::from(sms.get_phone())),
                        ("Text", Value::from(sms.subject())),
                    ])),
                ),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Mailjet server.")?;

        if 200 != status_code {
            let content = to_array(&response)?;
            let service_exception = get(at(&content, "requestError"), "serviceException");
            let error_message = text(get(service_exception, "messageId"));
            let error_info = text(get(service_exception, "text"));

            return Err(Error::http_transport(
                format!("Unable to send the SMS: {error_message} ({error_info})."),
                &response,
            ));
        }

        Ok(SentMessage::new(
            message.clone(),
            self.dsn_string(),
            PhpArray::new(),
        ))
    }
}

symfony_notifier::abstract_transport!(MailjetTransport);
