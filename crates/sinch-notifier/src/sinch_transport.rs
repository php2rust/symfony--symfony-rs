//! Port of Symfony\Component\Notifier\Bridge\Sinch\SinchTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sinch-notifier SinchTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{array, at, request, status_code, text, to_array};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "sms.api.sinch.com";

/// `final class SinchTransport extends AbstractTransport`.
pub struct SinchTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    account_sid: String,
    auth_token: String,
    from: String,
}

impl std::fmt::Debug for SinchTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SinchTransport")
            .field("account_sid", &self.account_sid)
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl SinchTransport {
    /// `SinchTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Sinch\\SinchTransport";

    /// `new SinchTransport($accountSid, $authToken, $from, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        account_sid: &str,
        auth_token: &str,
        from: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            account_sid: account_sid.to_owned(),
            auth_token: auth_token.to_owned(),
            from: from.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("sinch://{}?from={}", self.get_endpoint(), self.from)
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
            "{}://{}/xms/v1/{}/batches",
            self.base.http_scheme(),
            self.get_endpoint(),
            self.account_sid
        );
        let given = sms.get_from();
        let from = if given.is_empty() {
            self.from.clone()
        } else {
            given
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
                        ("from", Value::from(from.as_str())),
                        (
                            "to",
                            Value::Array(PhpArray::list([Value::from(sms.get_phone())])),
                        ),
                        ("body", Value::from(sms.subject())),
                    ])),
                ),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Sinch server.")?;

        if 201 != status_code {
            let error = to_array(&response)?;
            return Err(Error::http_transport(
                format!(
                    "Unable to send the SMS: {} ({}).",
                    text(at(&error, "text")),
                    text(at(&error, "code"))
                ),
                &response,
            ));
        }

        let success = to_array(&response)?;
        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(at(&success, "id")));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(SinchTransport);
