//! Port of Symfony\Component\Notifier\Bridge\OrangeSms\OrangeSmsTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/orange-sms-notifier OrangeSmsTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::url::urlencode;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, auth_basic, get, request, text, to_array,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "api.orange.com";

/// `urlencode($value)` as a string.
fn encoded(value: &str) -> String {
    String::from_utf8_lossy(&urlencode(value.as_bytes())).into_owned()
}

/// `$response->getStatusCode()` outside a `try`: the HTTP client's
/// exception goes up as it is.
fn status(response: &Response) -> Result<i64> {
    response
        .get_status_code()
        .map_err(|error| Error::from_throwable(Box::new(error)))
}

/// `final class OrangeSmsTransport extends AbstractTransport`.
pub struct OrangeSmsTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    client_id: String,
    client_secret: String,
    from: String,
    sender_name: Option<String>,
}

impl std::fmt::Debug for OrangeSmsTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OrangeSmsTransport")
            .field("client_id", &self.client_id)
            .field("from", &self.from)
            .field("sender_name", &self.sender_name)
            .finish_non_exhaustive()
    }
}

impl OrangeSmsTransport {
    /// `OrangeSmsTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\OrangeSms\\OrangeSmsTransport";

    /// `new OrangeSmsTransport($clientID, $clientSecret, $from,
    /// $senderName, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        client_id: &str,
        client_secret: &str,
        from: &str,
        sender_name: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            client_id: client_id.to_owned(),
            client_secret: client_secret.to_owned(),
            from: from.to_owned(),
            sender_name: sender_name.map(str::to_owned),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        match &self.sender_name {
            Some(sender_name) => format!(
                "orange-sms://{}?from={}&sender_name={sender_name}",
                self.get_endpoint(),
                self.from
            ),
            None => format!("orange-sms://{}?from={}", self.get_endpoint(), self.from),
        }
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
        let url = format!(
            "{}://{}/smsmessaging/v1/outbound/{}/requests",
            self.base.http_scheme(),
            self.get_endpoint(),
            encoded(&format!("tel:{from}"))
        );
        let mut request_body = array([
            ("address", Value::from(format!("tel:{}", sms.get_phone()))),
            ("senderAddress", Value::from(format!("tel:{from}"))),
            (
                "outboundSMSTextMessage",
                Value::Array(array([("message", Value::from(sms.subject()))])),
            ),
        ]);

        if let Some(sender_name) = &self.sender_name {
            request_body.insert("senderName", Value::from(encoded(sender_name)));
        }
        let payload = array([("outboundSMSMessageRequest", Value::Array(request_body))]);

        let response = request(
            &self.client,
            "POST",
            &url,
            array([
                ("auth_bearer", Value::from(self.get_access_token()?)),
                ("json", Value::Array(payload)),
            ]),
        )?;

        if 201 != status(&response)? {
            let content = to_array(&response)?;
            let exception = get(at(&content, "requestError"), "serviceException");
            let error_message = text(get(exception, "messageId"));
            let error_info = text(get(exception, "text"));

            return Err(Error::http_transport(
                format!("Unable to send the SMS: \"{error_message}\" ({error_info})."),
                &response,
            ));
        }

        Ok(SentMessage::new(
            message.clone(),
            self.dsn_string(),
            PhpArray::new(),
        ))
    }

    fn get_access_token(&self) -> Result<String> {
        let url = format!(
            "{}://{}/oauth/v3/token",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let headers = array([
            (
                "Content-Type",
                Value::from("application/x-www-form-urlencoded"),
            ),
            ("Accept", Value::from("application/json")),
        ]);
        let args = array([("grant_type", Value::from("client_credentials"))]);

        let response = request(
            &self.client,
            "POST",
            &url,
            array([
                (
                    "auth_basic",
                    auth_basic(&self.client_id, &self.client_secret),
                ),
                ("headers", Value::Array(headers)),
                ("body", Value::Array(args)),
            ]),
        )?;

        if 200 != status(&response)? {
            return Err(Error::http_transport(
                "Failed to get Orange access token.",
                &response,
            ));
        }

        let token = response
            .to_array(true)
            .map_err(|error| Error::from_throwable(Box::new(error)))?;
        Ok(text(at(&token, "access_token")))
    }
}

symfony_notifier::abstract_transport!(OrangeSmsTransport);
