//! Port of Symfony\Component\Notifier\Bridge\Termii\TermiiTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/termii-notifier TermiiTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{
    array, at, content, preg_match, request, status_code, str_or, text, to_array, without_empty,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::TermiiOptions;

const HOST: &str = "api.ng.termii.com";

/// `Symfony\Component\HttpClient\Exception\JsonException`.
const JSON_EXCEPTION: &str = "Symfony\\Component\\HttpClient\\Exception\\JsonException";

/// `final class TermiiTransport extends AbstractTransport`.
pub struct TermiiTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    api_key: String,
    from: String,
    channel: String,
}

impl std::fmt::Debug for TermiiTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TermiiTransport")
            .field("from", &self.from)
            .field("channel", &self.channel)
            .finish_non_exhaustive()
    }
}

/// `$options[$key] ??= $default`.
fn or_default(options: &mut PhpArray, key: &str, default: &str) {
    if at(options, key).is_null() {
        options.insert(key, Value::from(default));
    }
}

impl TermiiTransport {
    /// `TermiiTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Termii\\TermiiTransport";

    /// `new TermiiTransport($apiKey, $from, $channel, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        api_key: &str,
        from: &str,
        channel: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            api_key: api_key.to_owned(),
            from: from.to_owned(),
            channel: channel.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "termii://{}?from={}&channel={}",
            self.get_endpoint(),
            self.from,
            self.channel
        )
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<SmsMessage, TermiiOptions>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(sms) = message.downcast_ref::<SmsMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                SmsMessage::CLASS,
                message.class(),
            ));
        };

        let mut options = sms.options().map_or_else(PhpArray::new, |o| o.to_array());
        options.insert("api_key", Value::from(self.api_key.as_str()));
        options.insert("sms", Value::from(sms.subject()));
        let from = text(&str_or(&sms.get_from(), Value::from(self.from.as_str())));
        options.insert("from", Value::from(from.as_str()));
        options.insert("to", Value::from(sms.get_phone()));
        or_default(&mut options, "channel", &self.channel);
        or_default(&mut options, "type", "plain");

        if !preg_match("/^[a-zA-Z0-9\\s]{3,11}$/", &from)?
            && !preg_match("/^\\+?[1-9]\\d{1,14}$/", &from)?
        {
            return Err(Error::invalid_argument(format!(
                "The \"From\" number \"{from}\" is not a valid phone number, shortcode, or alphanumeric sender ID."
            )));
        }

        let endpoint = format!(
            "{}://{}/api/sms/send",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([("json", Value::Array(without_empty(&options)))]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Termii server.")?;

        if 200 != status_code {
            let message = match response.to_array(false) {
                Ok(error) => match at(&error, "message") {
                    Value::Null => "unknown error".to_owned(),
                    message => text(message),
                },
                Err(error) if error.is_a(JSON_EXCEPTION) => content(&response)?,
                Err(error) => return Err(Error::from_throwable(Box::new(error))),
            };
            return Err(Error::http_transport(
                format!("Unable to send the SMS - status code: \"{status_code}\": \"{message}\"."),
                &response,
            ));
        }

        let success = to_array(&response)?;
        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(at(&success, "message_id")));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(TermiiTransport);
