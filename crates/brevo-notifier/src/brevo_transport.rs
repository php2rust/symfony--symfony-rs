//! Port of Symfony\Component\Notifier\Bridge\Brevo\BrevoTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/brevo-notifier BrevoTransport.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, content, request, status_code, str_or, text, to_array,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::BrevoOptions;

const HOST: &str = "api.brevo.com";

/// `final class BrevoTransport extends AbstractTransport`.
pub struct BrevoTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    api_key: String,
    sender: String,
}

impl std::fmt::Debug for BrevoTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BrevoTransport")
            .field("sender", &self.sender)
            .finish_non_exhaustive()
    }
}

impl BrevoTransport {
    /// `BrevoTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Brevo\\BrevoTransport";

    /// `new BrevoTransport($apiKey, $sender, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        api_key: &str,
        sender: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            api_key: api_key.to_owned(),
            sender: sender.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("brevo://{}?sender={}", self.get_endpoint(), self.sender)
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<SmsMessage, BrevoOptions>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(sms) = message.downcast_ref::<SmsMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                SmsMessage::CLASS,
                message.class(),
            ));
        };

        let sender = str_or(&sms.get_from(), Value::from(self.sender.as_str()));

        let options = match sms.options() {
            Some(options) if !(&*options as &dyn Any).is::<BrevoOptions>() => {
                return Err(Error::unsupported_options(
                    Self::CLASS,
                    BrevoOptions::CLASS,
                    &options.class(),
                ));
            }
            Some(options) => options.to_array(),
            None => PhpArray::new(),
        };

        let mut body = array([
            ("sender", sender),
            ("recipient", Value::from(sms.get_phone())),
            ("content", Value::from(sms.subject())),
        ]);
        for key in ["webUrl", "type", "tag"] {
            let value = at(&options, key);
            if !value.is_null() {
                body.insert(key, value.clone());
            }
        }

        let mut headers = PhpArray::new();
        headers.insert("api-key", Value::from(self.api_key.as_str()));
        let response = request(
            &self.client,
            "POST",
            &format!(
                "{}://{}/v3/transactionalSMS/send",
                self.base.http_scheme(),
                self.get_endpoint()
            ),
            array([
                ("json", Value::Array(body)),
                ("headers", Value::Array(headers)),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Brevo server.")?;

        if 201 != status_code {
            let error = to_array(&response)?;
            let message = match at(&error, "message") {
                Value::Null => content(&response)?,
                message => text(message),
            };
            return Err(Error::http_transport(
                format!("Unable to send the SMS: {message}"),
                &response,
            ));
        }

        let success = to_array(&response)?;

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(at(&success, "messageId")));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(BrevoTransport);
