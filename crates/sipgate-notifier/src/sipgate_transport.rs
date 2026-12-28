//! Port of Symfony\Component\Notifier\Bridge\Sipgate\SipgateTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sipgate-notifier SipgateTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, json};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, auth_basic, nullable, request, status_code,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "api.sipgate.com";

/// `final class SipgateTransport extends AbstractTransport`.
pub struct SipgateTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    token_id: String,
    token: String,
    sender_id: Option<String>,
}

impl std::fmt::Debug for SipgateTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SipgateTransport")
            .field("token_id", &self.token_id)
            .field("sender_id", &self.sender_id)
            .finish_non_exhaustive()
    }
}

impl SipgateTransport {
    /// `SipgateTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Sipgate\\SipgateTransport";

    /// `new SipgateTransport($tokenId, $token, $senderId, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        token_id: &str,
        token: &str,
        sender_id: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            token_id: token_id.to_owned(),
            token: token.to_owned(),
            sender_id: sender_id.map(str::to_owned),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "sipgate://{}?senderId={}",
            self.get_endpoint(),
            self.sender_id.as_deref().unwrap_or_default()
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

        let endpoint = format!(
            "{}://{}/v2/sessions/sms",
            self.base.http_scheme(),
            self.get_endpoint()
        );

        let options = array([
            ("smsId", nullable(self.sender_id.as_deref())),
            ("message", Value::from(sms.subject())),
            ("recipient", Value::from(sms.get_phone())),
        ]);
        let body = json::encode(&Value::Array(options), 0, 512)
            .ok()
            .and_then(|encoded| encoded.json)
            .unwrap_or_default();

        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                (
                    "headers",
                    Value::Array(array([
                        ("Accept", Value::from("application/json")),
                        ("Content-Type", Value::from("application/json")),
                    ])),
                ),
                ("auth_basic", auth_basic(&self.token_id, &self.token)),
                ("body", Value::from(body)),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Sipgate server.")?;

        let reason = match status_code {
            204 => {
                return Ok(SentMessage::new(
                    message.clone(),
                    self.dsn_string(),
                    PhpArray::new(),
                ));
            }
            401 => " - tokenId or token is wrong",
            402 => " - insufficient funds",
            403 => {
                " - no permission to use sms feature or password must be reset or senderId is wrong"
            }
            _ => "",
        };
        Err(Error::http_transport(
            format!("Unable to send SMS with Sipgate: Error code {status_code}{reason}."),
            &response,
        ))
    }
}

symfony_notifier::abstract_transport!(SipgateTransport);
