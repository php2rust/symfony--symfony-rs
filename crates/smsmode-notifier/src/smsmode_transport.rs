//! Port of Symfony\Component\Notifier\Bridge\Smsmode\SmsmodeTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/smsmode-notifier SmsmodeTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::abstract_transport::supports_with_options;
use symfony_notifier::transport::http_support::{
    array, array_filter, at, content, nullable, preg_match, request, status_code, str_or, text,
    to_array,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

use crate::SmsmodeOptions;

const HOST: &str = "rest.smsmode.com";

/// `final class SmsmodeTransport extends AbstractTransport`.
pub struct SmsmodeTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    api_key: String,
    from: Option<String>,
}

impl std::fmt::Debug for SmsmodeTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SmsmodeTransport")
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl SmsmodeTransport {
    /// `SmsmodeTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Smsmode\\SmsmodeTransport";

    /// `new SmsmodeTransport($apiKey, $from, $client, $dispatcher)`.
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
            "smsmode://{}{}",
            self.get_endpoint(),
            self.from
                .as_ref()
                .map_or_else(String::new, |from| format!("?from={from}"))
        )
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<SmsMessage, SmsmodeOptions>(message)
    }

    /// <https://dev.smsmode.com/sms/v1/message>.
    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(sms) = message.downcast_ref::<SmsMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                SmsMessage::CLASS,
                message.class(),
            ));
        };

        let endpoint = format!(
            "{}://{}/sms/v1/messages",
            self.base.http_scheme(),
            self.get_endpoint()
        );

        let mut options = sms.options().map_or_else(PhpArray::new, |o| o.to_array());
        set_nested(&mut options, "body", "text", Value::from(sms.subject()));
        set_nested(
            &mut options,
            "recipient",
            "to",
            Value::from(sms.get_phone()),
        );
        let from = str_or(&sms.get_from(), nullable(self.from.as_deref()));
        options.insert("from", from.clone());

        if !preg_match("/^[a-zA-Z0-9\\s]{1,11}$/", &text(&from))? {
            return Err(Error::invalid_argument(format!(
                "The \"From\" value \"{}\" is not a valid sender ID.",
                text(&from)
            )));
        }

        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                (
                    "headers",
                    Value::Array(array([
                        ("X-Api-Key", Value::from(self.api_key.as_str())),
                        ("Accept", Value::from("application/json")),
                    ])),
                ),
                ("json", Value::Array(array_filter(&options))),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Smsmode server.")?;

        if 201 != status_code {
            let error = content(&response)?;
            return Err(Error::http_transport(
                format!(
                    "Unable to send the SMS - \"{}\".",
                    if error.is_empty() || error == "0" {
                        "unknown failure"
                    } else {
                        error.as_str()
                    }
                ),
                &response,
            ));
        }

        let success = to_array(&response)?;

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(at(&success, "messageId")));

        Ok(sent_message)
    }
}

/// `$options[$outer][$inner] = $value`.
fn set_nested(options: &mut PhpArray, outer: &str, inner: &str, value: Value) {
    let mut nested = match at(options, outer) {
        Value::Array(nested) => nested.clone(),
        _ => PhpArray::new(),
    };
    nested.insert(inner, value);
    options.insert(outer, Value::Array(nested));
}

symfony_notifier::abstract_transport!(SmsmodeTransport);
