//! Port of Symfony\Component\Notifier\Bridge\Sevenio\SevenIoTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sevenio-notifier SevenIoTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::filter::{FILTER_VALIDATE_BOOL, filter_var};
use php2rs_compatibility_tools::value::ops::to_int;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, nullable, request, status_code, text, to_array,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

const HOST: &str = "gateway.seven.io";

/// `final class SevenIoTransport extends AbstractTransport`.
pub struct SevenIoTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    api_key: String,
    from: Option<String>,
}

impl std::fmt::Debug for SevenIoTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SevenIoTransport")
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl SevenIoTransport {
    /// `SevenIoTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Sevenio\\SevenIoTransport";

    /// `new SevenIoTransport($apiKey, $from, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        api_key: &str,
        from: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            api_key: api_key.to_owned(),
            from: from.map(str::to_owned),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "sevenio://{}{}",
            self.get_endpoint(),
            self.from
                .as_ref()
                .map_or_else(String::new, |from| format!("?from={from}"))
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
            nullable(self.from.as_deref())
        } else {
            Value::from(given.as_str())
        };
        let endpoint = format!(
            "{}://{}/api/sms",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                (
                    "headers",
                    Value::Array(array([
                        ("Content-Type", Value::from("application/json")),
                        ("SentWith", Value::from("symfony/sevenio-notifier")),
                        ("X-Api-Key", Value::from(self.api_key.as_str())),
                    ])),
                ),
                (
                    "json",
                    Value::Array(array([
                        ("from", from),
                        ("json", Value::Int(1)),
                        ("text", Value::from(sms.subject())),
                        ("to", Value::from(sms.get_phone())),
                    ])),
                ),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote seven.io server.")?;

        if 200 != status_code {
            let error = to_array(&response)?;
            return Err(Error::http_transport(
                format!(
                    "Unable to send the SMS: \"{}\" ({}).",
                    text(at(&error, "description")),
                    text(at(&error, "code"))
                ),
                &response,
            ));
        }

        let success = to_array(&response)?;
        let mut messages: Vec<Value> = match at(&success, "messages") {
            Value::Array(messages) => messages.values().cloned().collect(),
            _ => Vec::new(),
        };
        let code = to_int(at(&success, "success"));

        if 101 == code {
            // 101 means that sending to at least one recipient failed
            messages.retain(|message| {
                let Value::Array(message) = message else {
                    return false;
                };
                matches!(
                    filter_var(at(message, "success"), FILTER_VALIDATE_BOOL, &Value::Int(0)),
                    Ok(Value::Bool(true))
                )
            });
        }

        let first = match messages.first() {
            Some(Value::Array(first)) if [100, 101].contains(&code) => first,
            _ => {
                return Err(Error::http_transport(
                    format!(
                        "Unable to send the SMS: \"{}\".",
                        text(at(&success, "success"))
                    ),
                    &response,
                ));
            }
        };

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&to_int(at(first, "id")).to_string());

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(SevenIoTransport);
