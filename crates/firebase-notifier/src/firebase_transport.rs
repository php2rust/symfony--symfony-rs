//! Port of Symfony\Component\Notifier\Bridge\Firebase\FirebaseTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/firebase-notifier FirebaseTransport.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{ChatMessage, MessageInterface, SentMessage, SharedMessage};
use symfony_notifier::transport::http_support::{
    array, array_filter, at, content, get, request, status_code, text,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

use crate::firebase_options::is_firebase_options;

const HOST: &str = "fcm.googleapis.com/fcm/send";

/// `final class FirebaseTransport extends AbstractTransport`.
pub struct FirebaseTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    token: String,
}

impl std::fmt::Debug for FirebaseTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FirebaseTransport").finish_non_exhaustive()
    }
}

impl FirebaseTransport {
    /// `FirebaseTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Firebase\\FirebaseTransport";

    /// `new FirebaseTransport($token, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        token: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            token: token.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("firebase://{}", self.get_endpoint())
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        message.downcast_ref::<ChatMessage>().is_some()
            && message
                .options()
                .is_none_or(|options| is_firebase_options(&*options))
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        if message.downcast_ref::<ChatMessage>().is_none() {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                ChatMessage::CLASS,
                message.class(),
            ));
        }

        let endpoint = format!("https://{}", self.get_endpoint());
        let mut options = message
            .options()
            .map_or_else(PhpArray::new, |options| options.to_array());
        options.insert(
            "to",
            message.recipient_id().map_or(Value::Null, Value::from),
        );

        if !at(&options, "to").is_truthy() {
            return Err(Error::invalid_argument(format!(
                "The \"{}\" transport required the \"to\" option to be set.",
                Self::CLASS
            )));
        }

        let mut notification = match at(&options, "notification") {
            Value::Array(notification) => notification.clone(),
            _ => PhpArray::new(),
        };
        notification.insert("body", Value::from(message.subject()));
        options.insert("notification", Value::Array(notification));
        if matches!(at(&options, "data"), Value::Null) {
            options.insert("data", Value::Array(PhpArray::new()));
        }

        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                (
                    "headers",
                    Value::Array(array([(
                        "Authorization",
                        Value::from(format!("key={}", self.token)),
                    )])),
                ),
                ("json", Value::Array(array_filter(&options))),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Firebase server.")?;

        let headers = response
            .get_headers(false)
            .map_err(|error| Error::from_throwable(Box::new(error)))?;
        let content_type = text(get(at(&headers, "content-type"), 0));
        let json_contents = if content_type.starts_with("application/json") {
            Some(
                response
                    .to_array(false)
                    .map_err(|error| Error::from_throwable(Box::new(error)))?,
            )
        } else {
            None
        };

        let error = json_contents
            .as_ref()
            .filter(|contents| !contents.is_empty())
            .map(|contents| get(get(at(contents, "results"), 0), "error"))
            .filter(|error| !matches!(error, Value::Null));
        let error_message = if let Some(error) = error {
            Some(text(error))
        } else if 200 != status_code {
            Some(content(&response)?)
        } else {
            None
        };

        if let Some(error_message) = error_message {
            return Err(Error::http_transport(
                format!("Unable to post the Firebase message: {error_message}"),
                &response,
            ));
        }

        let success = response
            .to_array(false)
            .map_err(|error| Error::from_throwable(Box::new(error)))?;
        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        let message_id = get(get(at(&success, "results"), 0), "message_id");
        sent_message.set_message_id(&match message_id {
            Value::Null => String::new(),
            message_id => text(message_id),
        });

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(FirebaseTransport);
