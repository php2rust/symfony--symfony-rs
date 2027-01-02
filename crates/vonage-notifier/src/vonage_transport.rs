//! Port of Symfony\Component\Notifier\Bridge\Vonage\VonageTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/vonage-notifier VonageTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, get, request, status_code, str_or, text,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

/// See <https://developer.vonage.com/messaging/sms/overview>.
const HOST: &str = "rest.nexmo.com";

/// `Symfony\Contracts\HttpClient\Exception\TransportExceptionInterface`.
const TRANSPORT: &str = "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";

/// `final class VonageTransport extends AbstractTransport`.
pub struct VonageTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    api_key: String,
    api_secret: String,
    from: String,
}

impl std::fmt::Debug for VonageTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VonageTransport")
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl VonageTransport {
    /// `VonageTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Vonage\\VonageTransport";

    /// `new VonageTransport($apiKey, $apiSecret, $from, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        api_key: &str,
        api_secret: &str,
        from: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            api_key: api_key.to_owned(),
            api_secret: api_secret.to_owned(),
            from: from.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("vonage://{}?from={}", self.get_endpoint(), self.from)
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

        let response = request(
            &self.client,
            "POST",
            &format!(
                "{}://{}/sms/json",
                self.base.http_scheme(),
                self.get_endpoint()
            ),
            array([(
                "body",
                Value::Array(array([
                    (
                        "from",
                        str_or(&sms.get_from(), Value::from(self.from.as_str())),
                    ),
                    ("to", Value::from(sms.get_phone())),
                    ("text", Value::from(sms.subject())),
                    ("api_key", Value::from(self.api_key.as_str())),
                    ("api_secret", Value::from(self.api_secret.as_str())),
                ])),
            )]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Vonage server.")?;
        if 200 != status_code {
            return Err(Error::http_transport(
                format!("Unable to send the SMS: Vonage returned HTTP {status_code}."),
                &response,
            ));
        }

        let result = match response.to_array(false) {
            Ok(result) => result,
            Err(error) if error.is_a(TRANSPORT) => {
                return Err(Error::http_transport(
                    "Could not reach the remote Vonage server.",
                    &response,
                )
                .with_previous(Arc::new(error)));
            }
            Err(error) => return Err(Error::from_throwable(Box::new(error))),
        };

        if let Value::Array(messages) = at(&result, "messages") {
            for msg in messages.values() {
                if get(msg, "status").is_truthy() {
                    return Err(Error::http_transport(
                        format!(
                            "Unable to send the SMS: {} (code \"{}\").",
                            text(get(msg, "error-text")),
                            text(get(msg, "status"))
                        ),
                        &response,
                    ));
                }
            }
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(get(get(at(&result, "messages"), 0), "message-id")));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(VonageTransport);
