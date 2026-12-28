//! Port of Symfony\Component\Notifier\Bridge\Prelude\PreludeTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/prelude-notifier PreludeTransport.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, SentMessage, SharedMessage, SmsMessage};
use symfony_notifier::transport::http_support::{array, at, content, request, text, to_array};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

use crate::PreludeOptions;

const HOST: &str = "api.prelude.dev";

const TRANSPORT: &str = "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";

/// `final class PreludeTransport extends AbstractTransport`.
pub struct PreludeTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    api_key: String,
    sender: String,
}

impl std::fmt::Debug for PreludeTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreludeTransport")
            .field("sender", &self.sender)
            .finish_non_exhaustive()
    }
}

impl PreludeTransport {
    /// `PreludeTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Prelude\\PreludeTransport";

    /// `new PreludeTransport($apiKey, $sender, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        api_key: &str,
        sender: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            api_key: api_key.to_owned(),
            sender: sender.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("prelude://{}?sender={}", self.get_endpoint(), self.sender)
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

        let options = match message.options() {
            Some(options) => {
                if !(&*options as &dyn Any).is::<PreludeOptions>() {
                    return Err(Error::unsupported_options(
                        Self::CLASS,
                        PreludeOptions::CLASS,
                        &options.class(),
                    ));
                }
                options.to_array()
            }
            None => PhpArray::new(),
        };

        let mut body = array([("to", Value::from(sms.get_phone()))]);

        if !self.sender.is_empty() && self.sender != "0" {
            body.insert("from", Value::from(self.sender.as_str()));
        }

        if options
            .get(&Key::from("template_id"))
            .is_none_or(Value::is_null)
        {
            return Err(Error::logic(format!(
                "The \"template_id\" option is required for the \"{}\" transport.",
                Self::CLASS
            )));
        }

        // array_merge(): the option keys are strings.
        for (key, value) in options.iter() {
            body.insert(key.clone(), value.clone());
        }

        let endpoint = format!(
            "{}://{}/v2/notify",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("json", Value::Array(body)),
                (
                    "headers",
                    Value::Array(array([(
                        "Authorization",
                        Value::from(format!("Bearer {}", self.api_key)),
                    )])),
                ),
            ]),
        )?;

        let status_code = match response.get_status_code() {
            Ok(status_code) => status_code,
            Err(error) if error.is_a(TRANSPORT) => {
                let message = error.message().to_string();
                let message = if message.is_empty() || message == "0" {
                    content(&response)?
                } else {
                    message
                };
                return Err(Error::http_transport(
                    format!("Unable to send the SMS: {message}"),
                    &response,
                ));
            }
            Err(error) => return Err(Error::from_throwable(Box::new(error))),
        };

        if 200 != status_code && 201 != status_code {
            let error = to_array(&response)?;
            let message = match at(&error, "message") {
                Value::Null => content(&response)?,
                message => text(message),
            };

            return Err(Error::http_transport(
                format!("Unable to send the SMS: {message}"),
                &response,
            ));
        }

        let success = to_array(&response)?;

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        let id = at(&success, "id");
        if !id.is_null() {
            sent_message.set_message_id(&text(id));
        }

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(PreludeTransport);
