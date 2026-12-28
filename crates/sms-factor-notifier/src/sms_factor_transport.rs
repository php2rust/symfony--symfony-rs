//! Port of Symfony\Component\Notifier\Bridge\SmsFactor\SmsFactorTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sms-factor-notifier SmsFactorTransport.php

use std::cmp::Ordering;
use std::sync::Arc;

use php2rs_compatibility_tools::value::ops::compare;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, array_filter, at, http_build_query, nullable, random_hex, request, status_code, text,
    to_array,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

use crate::SmsFactorPushType;

const HOST: &str = "api.smsfactor.com";

/// `final class SmsFactorTransport extends AbstractTransport`.
pub struct SmsFactorTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    token_api: String,
    sender: Option<String>,
    push_type: Option<SmsFactorPushType>,
}

impl std::fmt::Debug for SmsFactorTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SmsFactorTransport")
            .field("sender", &self.sender)
            .field("push_type", &self.push_type)
            .finish_non_exhaustive()
    }
}

impl SmsFactorTransport {
    /// `SmsFactorTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\SmsFactor\\SmsFactorTransport";

    /// `new SmsFactorTransport($tokenApi, $sender, $pushType, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        token_api: &str,
        sender: Option<&str>,
        push_type: Option<SmsFactorPushType>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            token_api: token_api.to_owned(),
            sender: sender.map(str::to_owned),
            push_type,
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        let query = array_filter(&array([
            ("sender", nullable(self.sender.as_deref())),
            (
                "push_type",
                nullable(self.push_type.map(SmsFactorPushType::value)),
            ),
        ]));
        let query = if query.is_empty() {
            String::new()
        } else {
            format!("?{}", http_build_query(&query))
        };
        format!("sms-factor://{}{query}", self.get_endpoint())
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

        let message_id = random_hex(7)?;
        let given = sms.get_from();
        let sender = if given.is_empty() {
            nullable(self.sender.as_deref())
        } else {
            Value::from(given.as_str())
        };
        let query = array([
            ("to", Value::from(sms.get_phone())),
            ("text", Value::from(sms.subject())),
            ("gsmsmsid", Value::from(message_id.as_str())),
            ("sender", sender),
            (
                "pushtype",
                nullable(self.push_type.map(SmsFactorPushType::value)),
            ),
        ]);

        let endpoint = format!("{}://{}/send", self.base.http_scheme(), self.get_endpoint());
        let response = request(
            &self.client,
            "GET",
            &endpoint,
            array([
                ("query", Value::Array(array_filter(&query))),
                ("auth_bearer", Value::from(self.token_api.as_str())),
                (
                    "headers",
                    Value::Array(array([("Accept", Value::from("application/json"))])),
                ),
            ]),
        )?;

        // The status code is read for its exception only: by PHP's
        // operator precedence, `1 !== $status ?? null || 200 !== $code`
        // is `1 !== $status`.
        status_code(&response, "Could not reach the remote SMSFactor server.")?;

        let response_data = to_array(&response)?;

        // `'...: '.$details ?? $message ?? '...'` is `'...: '.$details`.
        if !Value::Int(1).identical(at(&response_data, "status")) {
            return Err(Error::http_transport(
                format!(
                    "Unable to send the SMS: {}",
                    text(at(&response_data, "details"))
                ),
                &response,
            ));
        }
        if compare(&Value::Int(0), at(&response_data, "invalid")) == Ordering::Less {
            return Err(Error::http_transport(
                "Unable to send the SMS: Invalid phone number",
                &response,
            ));
        }
        if !Value::Int(1).identical(at(&response_data, "sent")) {
            return Err(Error::http_transport(
                "Unable to send the SMS: Unknown error",
                &response,
            ));
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&message_id);

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(SmsFactorTransport);
