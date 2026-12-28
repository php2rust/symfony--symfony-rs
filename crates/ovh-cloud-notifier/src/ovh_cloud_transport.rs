//! Port of Symfony\Component\Notifier\Bridge\OvhCloud\OvhCloudTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ovh-cloud-notifier OvhCloudTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::json::{self, JSON_UNESCAPED_SLASHES};
use php2rs_compatibility_tools::value::url::bin2hex;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use sha1::{Digest, Sha1};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, get, request, status_code, text, to_array,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "eu.api.ovh.com";

/// `final class OvhCloudTransport extends AbstractTransport`.
pub struct OvhCloudTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    application_key: String,
    application_secret: String,
    consumer_key: String,
    service_name: String,
    sender: Option<String>,
    no_stop_clause: bool,
}

impl std::fmt::Debug for OvhCloudTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OvhCloudTransport")
            .field("service_name", &self.service_name)
            .field("sender", &self.sender)
            .field("no_stop_clause", &self.no_stop_clause)
            .finish_non_exhaustive()
    }
}

impl OvhCloudTransport {
    /// `OvhCloudTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\OvhCloud\\OvhCloudTransport";

    /// `new OvhCloudTransport($applicationKey, $applicationSecret,
    /// $consumerKey, $serviceName, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        application_key: &str,
        application_secret: &str,
        consumer_key: &str,
        service_name: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            application_key: application_key.to_owned(),
            application_secret: application_secret.to_owned(),
            consumer_key: consumer_key.to_owned(),
            service_name: service_name.to_owned(),
            sender: None,
            no_stop_clause: false,
        })
    }

    /// `setNoStopClause($noStopClause)`.
    #[must_use]
    pub fn set_no_stop_clause(mut self, no_stop_clause: bool) -> Self {
        self.no_stop_clause = no_stop_clause;
        self
    }

    /// `setSender($sender)`.
    #[must_use]
    pub fn set_sender(mut self, sender: Option<&str>) -> Self {
        self.sender = sender.map(str::to_owned);
        self
    }

    /// `$this->sender` when it is truthy.
    fn truthy_sender(&self) -> Option<&str> {
        self.sender
            .as_deref()
            .filter(|sender| !sender.is_empty() && *sender != "0")
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "ovhcloud://{}?service_name={}{}",
            self.get_endpoint(),
            self.service_name,
            self.truthy_sender()
                .map_or_else(String::new, |sender| format!("&sender={sender}"))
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
            "{}://{}/1.0/sms/{}/jobs",
            self.base.http_scheme(),
            self.get_endpoint(),
            self.service_name
        );

        let mut content = array([
            ("charset", Value::from("UTF-8")),
            ("class", Value::from("flash")),
            ("coding", Value::from("8bit")),
            ("message", Value::from(sms.subject())),
            (
                "receivers",
                Value::Array(PhpArray::list([Value::from(sms.get_phone())])),
            ),
            ("noStopClause", Value::Bool(self.no_stop_clause)),
            ("priority", Value::from("medium")),
        ]);

        let from = sms.get_from();
        if !from.is_empty() {
            content.insert("sender", Value::from(from));
        } else if let Some(sender) = self.truthy_sender() {
            content.insert("sender", Value::from(sender));
        } else {
            content.insert("senderForResponse", Value::Bool(true));
        }

        let now = php2rs_compatibility_tools::value::clock::time() + self.calculate_time_delta()?;
        let mut headers = PhpArray::new();
        headers.insert(
            "X-Ovh-Application",
            Value::from(self.application_key.as_str()),
        );
        headers.insert("X-Ovh-Timestamp", Value::Int(now));
        headers.insert("Content-Type", Value::from("application/json"));

        let body = json::encode(&Value::Array(content), JSON_UNESCAPED_SLASHES, 512)
            .ok()
            .and_then(|encoded| encoded.json)
            .unwrap_or_default();
        headers.insert("X-Ovh-Consumer", Value::from(self.consumer_key.as_str()));
        headers.insert(
            "X-Ovh-Signature",
            Value::from(self.signature(&endpoint, &body, now)),
        );

        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("headers", Value::Array(headers)),
                ("body", Value::from(body)),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote OvhCloud server.")?;

        if 200 != status_code {
            let error = to_array(&response)?;
            let message = match at(&error, "message") {
                Value::Null => "Unknown error".to_owned(),
                message => text(message),
            };

            return Err(Error::http_transport(
                format!("Unable to send the SMS: \"{message}\"."),
                &response,
            ));
        }

        let success = to_array(&response)?;

        let id = get(at(&success, "ids"), 0);
        if id.is_null() {
            let invalid_receivers = match at(&success, "invalidReceivers") {
                Value::Array(receivers) => receivers.values().map(text).collect::<Vec<_>>(),
                _ => Vec::new(),
            };
            return Err(Error::http_transport(
                format!(
                    "Attempt to send the SMS to invalid receivers: \"{}\".",
                    invalid_receivers.join(",")
                ),
                &response,
            ));
        }

        let additional_info = array([(
            "totalCreditsRemoved",
            success
                .get(&Key::from("totalCreditsRemoved"))
                .cloned()
                .unwrap_or(Value::Null),
        )]);

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), additional_info);
        sent_message.set_message_id(&text(id));

        Ok(sent_message)
    }

    /// `'$1$'.sha1($toSign)` over the secret, the consumer key, the
    /// request and the time.
    fn signature(&self, endpoint: &str, body: &str, now: i64) -> String {
        let to_sign = format!(
            "{}+{}+POST+{endpoint}+{body}+{now}",
            self.application_secret, self.consumer_key
        );
        let sha1 = bin2hex(&Sha1::digest(to_sign.as_bytes()));
        format!("$1${}", String::from_utf8_lossy(&sha1))
    }

    /// `calculateTimeDelta()`: the server's time minus the local time.
    fn calculate_time_delta(&self) -> Result<i64> {
        let endpoint = format!(
            "{}://{}/1.0/auth/time",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(&self.client, "GET", &endpoint, PhpArray::new())?;

        let content = response
            .get_content(true)
            .map_err(|error| Error::from_throwable(Box::new(error)))?;
        let delta = php2rs_compatibility_tools::value::ops::sub(
            &Value::from(content),
            &Value::Int(php2rs_compatibility_tools::value::clock::time()),
        )
        .map_err(|thrown| Error::from_throwable(Box::new(thrown)))?;

        Ok(php2rs_compatibility_tools::value::ops::to_int(&delta))
    }
}

symfony_notifier::abstract_transport!(OvhCloudTransport);
