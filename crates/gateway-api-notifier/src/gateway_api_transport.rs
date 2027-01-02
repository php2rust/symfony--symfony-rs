//! Port of Symfony\Component\Notifier\Bridge\GatewayApi\GatewayApiTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/gateway-api-notifier GatewayApiTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, auth_basic, get, request, status_code, str_or, text, without_empty,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::GatewayApiOptions;

const HOST: &str = "gatewayapi.com";

/// `final class GatewayApiTransport extends AbstractTransport`.
pub struct GatewayApiTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    auth_token: String,
    from: String,
}

impl std::fmt::Debug for GatewayApiTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GatewayApiTransport")
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl GatewayApiTransport {
    /// `GatewayApiTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\GatewayApi\\GatewayApiTransport";

    /// `new GatewayApiTransport($authToken, $from, $client, $dispatcher)`.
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
        format!("gatewayapi://{}?from={}", self.get_endpoint(), self.from)
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<SmsMessage, GatewayApiOptions>(message)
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
        options.insert(
            "sender",
            str_or(&sms.get_from(), Value::from(self.from.as_str())),
        );
        options.insert(
            "recipients",
            Value::Array(PhpArray::list([Value::Array(array([(
                "msisdn",
                Value::from(sms.get_phone()),
            )]))])),
        );
        options.insert("message", Value::from(sms.subject()));

        let endpoint = format!(
            "{}://{}/rest/mtsms",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("auth_basic", auth_basic(&self.auth_token, "")),
                ("json", Value::Array(without_empty(&options))),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote GatewayApi server.")?;

        if 200 != status_code {
            return Err(Error::http_transport(
                format!("Unable to send the SMS: error {status_code}."),
                &response,
            ));
        }

        let content = response
            .to_array(false)
            .map_err(|error| Error::from_throwable(Box::new(error)))?;
        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(get(at(&content, "ids"), 0)));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(GatewayApiTransport);
