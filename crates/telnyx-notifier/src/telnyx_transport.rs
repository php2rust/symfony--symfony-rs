//! Port of Symfony\Component\Notifier\Bridge\Telnyx\TelnyxTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/telnyx-notifier TelnyxTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, get, preg_match, request, status_code, text, to_array,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "api.telnyx.com";

/// `final class TelnyxTransport extends AbstractTransport`.
pub struct TelnyxTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    api_key: String,
    from: String,
    messaging_profile_id: Option<String>,
}

impl std::fmt::Debug for TelnyxTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TelnyxTransport")
            .field("from", &self.from)
            .field("messaging_profile_id", &self.messaging_profile_id)
            .finish_non_exhaustive()
    }
}

impl TelnyxTransport {
    /// `TelnyxTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Telnyx\\TelnyxTransport";

    /// `new TelnyxTransport($apiKey, $from, $messagingProfileId, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        api_key: &str,
        from: &str,
        messaging_profile_id: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            api_key: api_key.to_owned(),
            from: from.to_owned(),
            messaging_profile_id: messaging_profile_id.map(str::to_owned),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        match &self.messaging_profile_id {
            Some(messaging_profile_id) => format!(
                "telnyx://{}?from={}&messaging_profile_id={messaging_profile_id}",
                self.get_endpoint(),
                self.from
            ),
            None => format!("telnyx://{}?from={}", self.get_endpoint(), self.from),
        }
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        message.downcast_ref::<SmsMessage>().is_some()
    }

    /// The sender checks before the request.
    fn check_from(&self, from: &str) -> Result<()> {
        if !preg_match("/^[+]+[1-9][0-9]{9,14}$/", from)? {
            if from.is_empty() {
                return Err(Error::incomplete_dsn("This phone number is invalid.", None));
            } else if self.messaging_profile_id.is_none() {
                return Err(Error::incomplete_dsn(
                    "The sending messaging profile must be specified.",
                    None,
                ));
            }

            if !preg_match("/^[a-zA-Z0-9 ]+$/", from)? {
                return Err(Error::incomplete_dsn("The Sender ID is invalid.", None));
            }
        }
        Ok(())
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
        let from = if given.is_empty() || given == "0" {
            self.from.clone()
        } else {
            given
        };

        self.check_from(&from)?;

        let endpoint = format!(
            "{}://{}/v2/messages",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("auth_bearer", Value::from(self.api_key.as_str())),
                (
                    "json",
                    Value::Array(array([
                        ("from", Value::from(from.as_str())),
                        ("to", Value::from(sms.get_phone())),
                        ("text", Value::from(sms.subject())),
                        (
                            "messaging_profile_id",
                            Value::from(self.messaging_profile_id.as_deref().unwrap_or_default()),
                        ),
                    ])),
                ),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Telnyx server.")?;

        if 200 != status_code {
            let error = to_array(&response)?;
            if at(&error, "errors").is_null() {
                return Err(Error::http_transport("Unable to send the SMS.", &response));
            }

            // `'...: '.$detail ?? 'Unknown reason'`: the concatenation binds
            // first, so the default never applies.
            return Err(Error::http_transport(
                format!(
                    "Unable to send the SMS: {}",
                    text(get(get(at(&error, "errors"), 0), "detail"))
                ),
                &response,
            ));
        }

        let success = to_array(&response)?;

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        let id = get(at(&success, "data"), "id");
        if !id.is_null() {
            sent_message.set_message_id(&text(id));
        }

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(TelnyxTransport);
