//! Port of Symfony\Component\Notifier\Bridge\WhatsApp\WhatsAppTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/whats-app-notifier WhatsAppTransport.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{ChatMessage, MessageInterface, SentMessage, SharedMessage};
use symfony_notifier::transport::http_support::{
    array, at, content, get, request, status_code, str_or, text, to_array,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::WhatsAppOptions;

const DECODING: &str = "Symfony\\Contracts\\HttpClient\\Exception\\DecodingExceptionInterface";

/// `messageBody($options, $subject)`.
fn message_body(options: Option<&WhatsAppOptions>, subject: &str) -> PhpArray {
    let Some(template) = options.and_then(WhatsAppOptions::get_template) else {
        return array([
            ("type", Value::from("text")),
            (
                "text",
                Value::Array(array([("body", Value::from(subject))])),
            ),
        ]);
    };

    let parameters = PhpArray::list(template.body_parameters.iter().map(|value| {
        Value::Array(array([
            ("type", Value::from("text")),
            ("text", Value::from(value.as_str())),
        ]))
    }));
    let components = if parameters.is_empty() {
        PhpArray::new()
    } else {
        PhpArray::list([Value::Array(array([
            ("type", Value::from("body")),
            ("parameters", Value::Array(parameters)),
        ]))])
    };

    array([
        ("type", Value::from("template")),
        (
            "template",
            Value::Array(array([
                ("name", Value::from(template.name.as_str())),
                (
                    "language",
                    Value::Array(array([(
                        "code",
                        Value::from(template.language_code.as_str()),
                    )])),
                ),
                ("components", Value::Array(components)),
            ])),
        ),
    ])
}

const HOST: &str = "graph.facebook.com";

/// `final class WhatsAppTransport extends AbstractTransport`.
pub struct WhatsAppTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    access_token: String,
    phone_number_id: String,
    api_version: String,
}

impl std::fmt::Debug for WhatsAppTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WhatsAppTransport")
            .field("phone_number_id", &self.phone_number_id)
            .field("api_version", &self.api_version)
            .finish_non_exhaustive()
    }
}

impl WhatsAppTransport {
    /// `WhatsAppTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\WhatsApp\\WhatsAppTransport";

    /// `new WhatsAppTransport($accessToken, $phoneNumberId, $apiVersion, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        access_token: &str,
        phone_number_id: &str,
        api_version: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            access_token: access_token.to_owned(),
            phone_number_id: phone_number_id.to_owned(),
            api_version: api_version.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "whatsapp://{}?phone_number_id={}&api_version={}",
            self.get_endpoint(),
            self.phone_number_id,
            self.api_version,
        )
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<ChatMessage, WhatsAppOptions>(message)
            && message.recipient_id().is_some_and(|to| !to.is_empty())
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(chat) = message.downcast_ref::<ChatMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                ChatMessage::CLASS,
                message.class(),
            ));
        };

        let options = message.options();
        let options = options
            .as_deref()
            .and_then(|options| (options as &dyn Any).downcast_ref::<WhatsAppOptions>());

        let Some(to) = message.recipient_id().filter(|to| !to.is_empty()) else {
            return Err(Error::invalid_argument(
                "Unable to send a WhatsApp message without a recipient phone number set via WhatsAppOptions::recipientPhoneNumber().",
            ));
        };

        let mut payload = array([
            ("messaging_product", Value::from("whatsapp")),
            ("recipient_type", Value::from("individual")),
            ("to", Value::from(to)),
        ]);
        for (key, value) in message_body(options, &chat.subject()).iter() {
            payload.insert(key.clone(), value.clone());
        }

        let endpoint = format!(
            "{}://{}/{}/{}/messages",
            self.base.http_scheme(),
            self.get_endpoint(),
            self.api_version,
            self.phone_number_id
        );

        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("auth_bearer", Value::from(self.access_token.as_str())),
                ("json", Value::Array(payload)),
            ]),
        )?;

        let status_code = status_code(
            &response,
            "Could not reach the remote Meta WhatsApp Cloud API server.",
        )?;

        if 200 != status_code {
            let error_message = match to_array(&response) {
                Ok(data) => text(get(at(&data, "error"), "message")),
                Err(error) if error.is_a(DECODING) => content(&response)?,
                Err(error) => return Err(error),
            };
            return Err(Error::http_transport(
                format!(
                    "Unable to send the WhatsApp message: error {status_code} (\"{}\").",
                    text(&str_or(&error_message, Value::from("unknown error")))
                ),
                &response,
            ));
        }

        let result = to_array(&response).map_err(|error| {
            if error.is_a(DECODING) {
                Error::http_transport(
                    "Unable to send the WhatsApp message: malformed response from the WhatsApp Cloud API.",
                    &response,
                )
                .with_previous(Arc::new(error))
            } else {
                error
            }
        })?;

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(get(get(at(&result, "messages"), 0), "id")));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(WhatsAppTransport);
