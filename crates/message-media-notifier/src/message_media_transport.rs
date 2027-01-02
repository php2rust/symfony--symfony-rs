//! Port of Symfony\Component\Notifier\Bridge\MessageMedia\MessageMediaTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/message-media-notifier MessageMediaTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, get, request, status_code, text, to_array, without_empty,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::MessageMediaOptions;

const HOST: &str = "api.messagemedia.com";

const DECODING: &str = "Symfony\\Contracts\\HttpClient\\Exception\\DecodingExceptionInterface";
const TRANSPORT: &str = "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";

/// `final class MessageMediaTransport extends AbstractTransport`.
pub struct MessageMediaTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    api_key: String,
    api_secret: String,
    from: Option<String>,
}

impl std::fmt::Debug for MessageMediaTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MessageMediaTransport")
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl MessageMediaTransport {
    /// `MessageMediaTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\MessageMedia\\MessageMediaTransport";

    /// `new MessageMediaTransport($apiKey, $apiSecret, $from, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        api_key: &str,
        api_secret: &str,
        from: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            api_key: api_key.to_owned(),
            api_secret: api_secret.to_owned(),
            from: from.map(str::to_owned),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        match &self.from {
            Some(from) => format!("messagemedia://{}?from={from}", self.get_endpoint()),
            None => format!("messagemedia://{}", self.get_endpoint()),
        }
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<SmsMessage, MessageMediaOptions>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(sms) = message.downcast_ref::<SmsMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                SmsMessage::CLASS,
                message.class(),
            ));
        };

        let mut options = message
            .options()
            .map_or_else(PhpArray::new, |options| options.to_array());
        let from = sms.get_from();
        let source_number = if from.is_empty() {
            self.from.as_deref().map_or(Value::Null, Value::from)
        } else {
            Value::from(from)
        };
        options.insert("source_number", source_number);
        options.insert("destination_number", Value::from(sms.get_phone()));
        options.insert("content", Value::from(sms.subject()));

        let endpoint = format!(
            "{}://{}/v1/messages",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                (
                    "auth_basic",
                    Value::Array(PhpArray::list([
                        Value::from(self.api_key.as_str()),
                        Value::from(self.api_secret.as_str()),
                    ])),
                ),
                (
                    "json",
                    Value::Array(array([(
                        "messages",
                        Value::Array(PhpArray::list([Value::Array(without_empty(&options))])),
                    )])),
                ),
            ]),
        )?;

        let status_code =
            status_code(&response, "Could not reach the remote MessageMedia server.")?;

        if 202 == status_code {
            let result = get(at(&to_array(&response)?, "messages"), 0).clone();
            let sent_message =
                SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
            sent_message.set_message_id(&text(get(&result, "message_id")));

            return Ok(sent_message);
        }

        let error_message = match response.to_array(false) {
            Ok(error) => {
                let detail = get(at(&error, "details"), 0);
                let message = at(&error, "message");
                if !detail.is_null() {
                    text(detail)
                } else if !message.is_null() {
                    text(message)
                } else {
                    "Unknown reason".to_owned()
                }
            }
            Err(error) if error.is_a(DECODING) || error.is_a(TRANSPORT) => {
                "Unknown reason".to_owned()
            }
            Err(error) => return Err(Error::from_throwable(Box::new(error))),
        };

        Err(Error::http_transport(
            format!("Unable to send the SMS: \"{error_message}\"."),
            &response,
        ))
    }
}

symfony_notifier::abstract_transport!(MessageMediaTransport);
