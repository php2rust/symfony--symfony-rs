//! Port of Symfony\Component\Notifier\Bridge\Novu\NovuTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/novu-notifier NovuTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, json};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, PushMessage, SentMessage, SharedMessage};
use symfony_notifier::transport::http_support::{array, at, request, status_code, text, to_array};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::NovuOptions;

const HOST: &str = "web.novu.co";

/// `class NovuTransport extends AbstractTransport`.
pub struct NovuTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    api_key: String,
}

impl std::fmt::Debug for NovuTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NovuTransport").finish_non_exhaustive()
    }
}

impl NovuTransport {
    /// `NovuTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Novu\\NovuTransport";

    /// `new NovuTransport($apiKey, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        api_key: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            api_key: api_key.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("novu://{}", self.get_endpoint())
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<PushMessage, NovuOptions>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(push) = message.downcast_ref::<PushMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                PushMessage::CLASS,
                message.class(),
            ));
        };

        let options = message
            .options()
            .map_or_else(PhpArray::new, |options| options.to_array());
        // Novu refuses lists here, an empty array must not be sent as []
        let or_null = |value: Value| {
            if value.is_truthy() {
                value
            } else {
                Value::Null
            }
        };
        let overrides = match at(&options, "overrides") {
            Value::Null => StdClass::object(PhpArray::new()),
            Value::Array(overrides) => StdClass::object(overrides.clone()),
            overrides => overrides.clone(),
        };
        let context = or_null(at(&options, "context").clone());
        // Invalid JSON is null.
        let payload = or_null(
            json::decode_object(push.get_content().as_bytes(), 512, false).unwrap_or(Value::Null),
        );

        let body = array([
            ("name", Value::from(push.subject())),
            (
                "to",
                Value::Array(array([
                    (
                        "subscriberId",
                        message.recipient_id().map_or(Value::Null, Value::from),
                    ),
                    ("firstName", at(&options, "firstName").clone()),
                    ("lastName", at(&options, "lastName").clone()),
                    ("email", at(&options, "email").clone()),
                    ("phone", at(&options, "phone").clone()),
                    ("avatar", at(&options, "avatar").clone()),
                    ("locale", at(&options, "locale").clone()),
                ])),
            ),
            ("payload", payload),
            ("overrides", overrides),
            ("context", context),
        ]);

        let endpoint = format!(
            "{}://{}/v1/events/trigger",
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
                        Value::from(format!("ApiKey {}", self.api_key)),
                    )])),
                ),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Novu server.")?;

        if 201 != status_code {
            let original_content = push.subject();
            let result = to_array(&response)?;
            let error = text(at(&result, "message"));
            return Err(Error::http_transport(
                format!(
                    "Unable to post the Novu message: \"{original_content}\" ({status_code}: \"{error}\")."
                ),
                &response,
            ));
        }

        Ok(SentMessage::new(
            message.clone(),
            self.dsn_string(),
            PhpArray::new(),
        ))
    }
}

symfony_notifier::abstract_transport!(NovuTransport);
