//! Port of Symfony\Component\Notifier\Bridge\Octopush\OctopushTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/octopush-notifier OctopushTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{array, request, status_code, text};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "www.octopush-dm.com";

const DECODING: &str = "Symfony\\Contracts\\HttpClient\\Exception\\DecodingExceptionInterface";

/// `final class OctopushTransport extends AbstractTransport`.
pub struct OctopushTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    user_login: String,
    api_key: String,
    from: String,
    r#type: String,
}

impl std::fmt::Debug for OctopushTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OctopushTransport")
            .field("user_login", &self.user_login)
            .field("from", &self.from)
            .field("type", &self.r#type)
            .finish_non_exhaustive()
    }
}

impl OctopushTransport {
    /// `OctopushTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Octopush\\OctopushTransport";

    /// `new OctopushTransport($userLogin, $apiKey, $from, $type, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        user_login: &str,
        api_key: &str,
        from: &str,
        r#type: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            user_login: user_login.to_owned(),
            api_key: api_key.to_owned(),
            from: from.to_owned(),
            r#type: r#type.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "octopush://{}?from={}&type={}",
            self.get_endpoint(),
            self.from,
            self.r#type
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

        let given = sms.get_from();
        let from = if given.is_empty() {
            self.from.clone()
        } else {
            given
        };

        let endpoint = format!(
            "{}://{}/api/sms/json",
            self.base.http_scheme(),
            self.get_endpoint()
        );

        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([(
                "body",
                Value::Array(array([
                    ("user_login", Value::from(self.user_login.as_str())),
                    ("api_key", Value::from(self.api_key.as_str())),
                    ("sms_text", Value::from(sms.subject())),
                    ("sms_recipients", Value::from(sms.get_phone())),
                    ("sms_sender", Value::from(from)),
                    ("sms_type", Value::from(self.r#type.as_str())),
                ])),
            )]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Octopush server.")?;

        let result = match response.to_array(false) {
            Ok(result) => result,
            Err(error) if error.is_a(DECODING) => {
                return Err(
                    Error::http_transport("Could not decode body to an array.", &response)
                        .with_previous(Arc::new(error)),
                );
            }
            Err(error) => return Err(Error::from_throwable(Box::new(error))),
        };

        let error_code = result
            .get(&Key::from("error_code"))
            .filter(|code| !code.is_null());
        let ticket = result
            .get(&Key::from("ticket"))
            .filter(|ticket| !ticket.is_null());
        let ok_code = error_code.is_none_or(|code| *code == Value::from("000"));
        let Some(ticket) = ticket.filter(|_| 200 == status_code && ok_code) else {
            return Err(Error::http_transport(
                format!(
                    "Unable to send the SMS: {}",
                    error_code.map_or_else(|| "unknown error".to_owned(), text)
                ),
                &response,
            ));
        };

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(ticket));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(OctopushTransport);
