//! Port of Symfony\Component\Notifier\Bridge\Smsense\SmsenseTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/smsense-notifier SmsenseTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, content, request, status_code, text, to_array,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "rest.smsense.com";

/// `final class SmsenseTransport extends AbstractTransport`.
pub struct SmsenseTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    auth_token: String,
    from: String,
}

impl std::fmt::Debug for SmsenseTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SmsenseTransport")
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl SmsenseTransport {
    /// `SmsenseTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Smsense\\SmsenseTransport";

    /// `new SmsenseTransport($authToken, $from, $client, $dispatcher)`.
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
        format!("smsense://{}?from={}", self.get_endpoint(), self.from)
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
            "{}://{}/rest/send_sms",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("auth_bearer", Value::from(self.auth_token.as_str())),
                (
                    "query",
                    Value::Array(array([
                        ("from", Value::from(from.as_str())),
                        ("message", Value::from(sms.subject())),
                        ("to", Value::from(sms.get_phone())),
                    ])),
                ),
                (
                    "headers",
                    Value::Array(array([
                        ("Accept", Value::from("application/json")),
                        ("Content-Type", Value::from("application/json")),
                        ("X-Version", Value::Int(1)),
                    ])),
                ),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote SMSense server.")?;

        if 200 != status_code {
            return Err(Error::http_transport(
                format!(
                    "Unable to post the SMSense message: {}",
                    content(&response)?
                ),
                &response,
            ));
        }

        let result = to_array(&response)?;

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(at(&result, "message_id")));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(SmsenseTransport);
