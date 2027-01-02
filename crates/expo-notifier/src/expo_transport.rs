//! Port of Symfony\Component\Notifier\Bridge\Expo\ExpoTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/expo-notifier ExpoTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, PushMessage, SentMessage, SharedMessage};
use symfony_notifier::transport::http_support::{
    array, at, content, get, request, status_code, text, without_empty,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::ExpoOptions;

const HOST: &str = "exp.host/--/api/v2/push/send";

/// `final class ExpoTransport extends AbstractTransport`.
pub struct ExpoTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    token: Option<String>,
}

impl std::fmt::Debug for ExpoTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExpoTransport").finish_non_exhaustive()
    }
}

impl ExpoTransport {
    /// `ExpoTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Expo\\ExpoTransport";

    /// `new ExpoTransport($token, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        token: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            token: token.map(str::to_owned),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("expo://{}", self.get_endpoint())
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<PushMessage, ExpoOptions>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(push) = message.downcast_ref::<PushMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                PushMessage::CLASS,
                message.class(),
            ));
        };

        let endpoint = format!("{}://{}", self.base.http_scheme(), self.get_endpoint());
        let mut options = message
            .options()
            .map_or_else(PhpArray::new, |options| options.to_array());
        if matches!(at(&options, "to"), Value::Null) {
            let to = message.recipient_id().map_or(Value::Null, Value::from);
            options.insert("to", to);
        }

        if !at(&options, "to").is_truthy() {
            return Err(Error::invalid_argument(format!(
                "The \"{}\" transport required the \"to\" option to be set.",
                Self::CLASS
            )));
        }

        if matches!(at(&options, "title"), Value::Null) {
            options.insert("title", Value::from(message.subject()));
        }
        if matches!(at(&options, "body"), Value::Null) {
            options.insert("body", Value::from(push.get_content()));
        }
        if matches!(at(&options, "data"), Value::Null) {
            options.insert("data", Value::Array(PhpArray::new()));
        }

        let authorization = match self.token.as_deref() {
            Some(token) if Value::from(token).is_truthy() => Value::from(format!("Bearer {token}")),
            _ => Value::Null,
        };
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                (
                    "headers",
                    Value::Array(array([("Authorization", authorization)])),
                ),
                ("json", Value::Array(without_empty(&options))),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Expo server.")?;

        let headers = response
            .get_headers(false)
            .map_err(|error| Error::from_throwable(Box::new(error)))?;
        let content_type = text(get(at(&headers, "content-type"), 0));
        let mut result = if content_type.starts_with("application/json") {
            Some(
                response
                    .to_array(false)
                    .map_err(|error| Error::from_throwable(Box::new(error)))?,
            )
        } else {
            None
        };

        if 200 != status_code {
            let error_message = match result
                .as_ref()
                .map_or(&Value::Null, |result| get(at(result, "error"), "message"))
            {
                Value::Null => content(&response)?,
                error_message => text(error_message),
            };

            return Err(Error::http_transport(
                format!("Unable to post the Expo message: {error_message}"),
                &response,
            ));
        }

        let result = match result.take() {
            Some(result) => result,
            None => response
                .to_array(false)
                .map_err(|error| Error::from_throwable(Box::new(error)))?,
        };

        let data = at(&result, "data");
        if Value::from("error").identical(get(data, "status")) {
            return Err(Error::http_transport(
                format!(
                    "Unable to post the Expo message: \"{}\" ({})",
                    text(get(data, "message")),
                    text(get(get(data, "details"), "error"))
                ),
                &response,
            ));
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(get(data, "id")));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(ExpoTransport);
