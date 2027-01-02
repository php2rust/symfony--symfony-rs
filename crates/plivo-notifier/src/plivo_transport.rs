//! Port of Symfony\Component\Notifier\Bridge\Plivo\PlivoTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/plivo-notifier PlivoTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, auth_basic, get, preg_match, request, status_code, text, to_array, without_empty,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::PlivoOptions;

const HOST: &str = "api.plivo.com";

/// `Symfony\Component\HttpClient\Exception\JsonException`.
const JSON_EXCEPTION: &str = "Symfony\\Component\\HttpClient\\Exception\\JsonException";

/// `final class PlivoTransport extends AbstractTransport`.
pub struct PlivoTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    auth_id: String,
    auth_token: String,
    from: String,
}

impl std::fmt::Debug for PlivoTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PlivoTransport")
            .field("auth_id", &self.auth_id)
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl PlivoTransport {
    /// `PlivoTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Plivo\\PlivoTransport";

    /// `new PlivoTransport($authId, $authToken, $from, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        auth_id: &str,
        auth_token: &str,
        from: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            auth_id: auth_id.to_owned(),
            auth_token: auth_token.to_owned(),
            from: from.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("plivo://{}?from={}", self.get_endpoint(), self.from)
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<SmsMessage, PlivoOptions>(message)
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
        let given = sms.get_from();
        let src = if given.is_empty() {
            self.from.clone()
        } else {
            given
        };
        options.insert("text", Value::from(sms.subject()));
        options.insert("src", Value::from(src.as_str()));
        options.insert("dst", Value::from(sms.get_phone()));

        if !preg_match("/^[a-zA-Z0-9\\s]{2,11}$/", &src)?
            && !preg_match("/^\\+?[1-9]\\d{1,14}$/", &src)?
        {
            return Err(Error::invalid_argument(format!(
                "The \"From\" number \"{src}\" is not a valid phone number, shortcode, or alphanumeric sender ID. Phone number must contain only numbers and optional + character."
            )));
        }

        let endpoint = format!(
            "{}://{}/v1/Account/{}/Message/",
            self.base.http_scheme(),
            self.get_endpoint(),
            self.auth_id
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("auth_basic", auth_basic(&self.auth_id, &self.auth_token)),
                ("json", Value::Array(without_empty(&options))),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Plivo server.")?;

        if 202 != status_code {
            let error = match response.to_array(false) {
                Ok(error) => error,
                Err(error) if error.is_a(JSON_EXCEPTION) => array([(
                    "error",
                    Value::from(
                        response
                            .get_content(false)
                            .map_err(|error| Error::from_throwable(Box::new(error)))?,
                    ),
                )]),
                Err(error) => return Err(Error::from_throwable(Box::new(error))),
            };
            let reason = match at(&error, "error") {
                Value::Null => "unknown error".to_owned(),
                reason => text(reason),
            };
            return Err(Error::http_transport(
                format!("Unable to send the SMS - status code: \"{status_code}\": \"{reason}\"."),
                &response,
            ));
        }

        let success = to_array(&response)?;
        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(get(at(&success, "message_uuid"), 0)));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(PlivoTransport);
