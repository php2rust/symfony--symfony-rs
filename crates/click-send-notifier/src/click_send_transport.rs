//! Port of Symfony\Component\Notifier\Bridge\ClickSend\ClickSendTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/click-send-notifier ClickSendTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, json};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, array_filter, at, auth_basic, content, get, http_build_query, nullable, preg_match,
    request, status_code, str_or, text, without_empty,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::ClickSendOptions;

const HOST: &str = "rest.clicksend.com";

/// `final class ClickSendTransport extends AbstractTransport`.
pub struct ClickSendTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    api_username: String,
    api_key: String,
    from: Option<String>,
    source: Option<String>,
    list_id: Option<String>,
    from_email: Option<String>,
}

impl std::fmt::Debug for ClickSendTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClickSendTransport")
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl ClickSendTransport {
    /// `ClickSendTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\ClickSend\\ClickSendTransport";

    /// `new ClickSendTransport($apiUsername, $apiKey, $from, $source,
    /// $listId, $fromEmail, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    #[expect(clippy::too_many_arguments, reason = "upstream's constructor")]
    pub fn new(
        api_username: &str,
        api_key: &str,
        from: Option<&str>,
        source: Option<&str>,
        list_id: Option<&str>,
        from_email: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            api_username: api_username.to_owned(),
            api_key: api_key.to_owned(),
            from: from.map(str::to_owned),
            source: source.map(str::to_owned),
            list_id: list_id.map(str::to_owned),
            from_email: from_email.map(str::to_owned),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        let query = array_filter(&array([
            ("from", nullable(self.from.as_deref())),
            ("source", nullable(self.source.as_deref())),
            ("list_id", nullable(self.list_id.as_deref())),
            ("from_email", nullable(self.from_email.as_deref())),
        ]));
        let query = if query.is_empty() {
            String::new()
        } else {
            format!("?{}", http_build_query(&query))
        };
        format!("clicksend://{}{query}", self.get_endpoint())
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<SmsMessage, ClickSendOptions>(message)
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
            "{}://{}/v3/sms/send",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let mut options = sms.options().map_or_else(PhpArray::new, |o| o.to_array());
        options.insert("body", Value::from(sms.subject()));
        options.insert(
            "from",
            str_or(&sms.get_from(), nullable(self.from.as_deref())),
        );
        for (key, default) in [
            ("source", &self.source),
            ("list_id", &self.list_id),
            ("from_email", &self.from_email),
        ] {
            if at(&options, key).is_null() {
                options.insert(key, nullable(default.as_deref()));
            }
        }

        let from = at(&options, "from");
        if !from.is_null() {
            let from = text(from);
            if !preg_match(r"/^[a-zA-Z0-9\s]{3,11}$/", &from)?
                && !preg_match(r"/^\+[1-9]\d{1,14}$/", &from)?
            {
                return Err(Error::invalid_argument(format!(
                    "The \"From\" number \"{from}\" is not a valid phone number, shortcode, or alphanumeric sender ID."
                )));
            }
        }

        if !at(&options, "list_id").is_truthy() {
            options.insert("to", Value::from(sms.get_phone()));
        }

        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("auth_basic", auth_basic(&self.api_username, &self.api_key)),
                (
                    "json",
                    Value::Array(array([(
                        "messages",
                        Value::Array(PhpArray::list([Value::Array(without_empty(&options))])),
                    )])),
                ),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote ClickSend server.")?;

        if 200 != status_code {
            let error = content(&response)?;
            let error = if error.is_empty() || error == "0" {
                "unknown failure".to_owned()
            } else {
                error
            };
            return Err(Error::http_transport(
                format!("Unable to send the SMS - \"{error}\"."),
                &response,
            ));
        }

        // `json_decode($response->getContent(false), true)['data']['messages'] ?? []`.
        let result =
            json::decode_assoc(content(&response)?.as_bytes(), 512, false).unwrap_or(Value::Null);
        if let Value::Array(results) = get(get(&result, "data"), "messages") {
            let accepted = results.values().any(|result| {
                let status = get(result, "status");
                status.is_null() || Value::from("SUCCESS").identical(status)
            });
            if !accepted && !results.is_empty() {
                let status = results
                    .get(&Key::Int(0))
                    .map_or(&Value::Null, |result| get(result, "status"));
                return Err(Error::http_transport(
                    format!("Unable to send the SMS: {}", text(status)),
                    &response,
                ));
            }
        }

        Ok(SentMessage::new(
            message.clone(),
            self.dsn_string(),
            PhpArray::new(),
        ))
    }
}

symfony_notifier::abstract_transport!(ClickSendTransport);
