//! Port of Symfony\Component\Notifier\Bridge\Pushy\PushyTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/pushy-notifier PushyTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{MessageInterface, PushMessage, SentMessage, SharedMessage};
use symfony_notifier::transport::http_support::{array, array_filter, at, request, text};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::PushyOptions;

const HOST: &str = "api.pushy.me";

const DECODING: &str = "Symfony\\Contracts\\HttpClient\\Exception\\DecodingExceptionInterface";
const TRANSPORT: &str = "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";

/// `final class PushyTransport extends AbstractTransport`.
pub struct PushyTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    api_key: String,
}

impl std::fmt::Debug for PushyTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PushyTransport").finish_non_exhaustive()
    }
}

impl PushyTransport {
    /// `PushyTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Pushy\\PushyTransport";

    /// `new PushyTransport($apiKey, $client, $dispatcher)`.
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
        format!("pushy://{}", self.get_endpoint())
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<PushMessage, PushyOptions>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(push) = message.downcast_ref::<PushMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                PushMessage::CLASS,
                message.class(),
            ));
        };

        let mut options = message
            .options()
            .map_or_else(PhpArray::new, |options| options.to_array());
        options.insert("data", Value::from(push.get_content()));
        let mut notification = match at(&options, "notification") {
            Value::Array(notification) => notification.clone(),
            _ => PhpArray::new(),
        };
        notification.insert("title", Value::from(push.subject()));
        options.insert("notification", Value::Array(notification));
        if options.get(&Key::from("to")).is_none_or(Value::is_null) {
            let to = message.recipient_id().map_or(Value::Null, Value::from);
            options.insert("to", to);
        }

        if !at(&options, "to").is_truthy() {
            return Err(Error::invalid_argument(format!(
                "The \"{}\" transport required the \"to\" option to be set.",
                Self::CLASS
            )));
        }

        let endpoint = format!(
            "{}://{}?api_key={}",
            self.base.http_scheme(),
            self.get_endpoint(),
            self.api_key
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                (
                    "headers",
                    Value::Array(array([
                        ("Accept", Value::from("application/json")),
                        ("Content-Type", Value::from("application/json")),
                    ])),
                ),
                ("json", Value::Array(array_filter(&options))),
            ]),
        )?;

        // No previous exception: its message holds the URL and the key.
        let unreachable =
            || Error::http_transport("Could not reach the remote Pushy server.", &response);
        let reached = response.get_status_code().and_then(|status_code| {
            response
                .get_content(false)
                .map(|content| (status_code, content.to_string_lossy().into_owned()))
        });
        let (status_code, content) = match reached {
            Ok(reached) => reached,
            Err(error) if error.is_a(TRANSPORT) => return Err(unreachable()),
            Err(error) => return Err(Error::from_throwable(Box::new(error))),
        };

        if 200 != status_code {
            return Err(Error::http_transport(
                format!("Unable to send the Pushy push notification: \"{content}\"."),
                &response,
            ));
        }

        let result = match response.to_array(false) {
            Ok(result) => result,
            Err(error) if error.is_a(DECODING) || error.is_a(TRANSPORT) => {
                return Err(Error::http_transport(
                    "Unable to send the Pushy push notification: Invalid response.",
                    &response,
                )
                .with_code(status_code));
            }
            Err(error) => return Err(Error::from_throwable(Box::new(error))),
        };

        let id = at(&result, "id");
        if id.is_null() {
            return Err(Error::http_transport(
                format!("Unable to find the message ID within the Pushy response: \"{content}\"."),
                &response,
            ));
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(id));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(PushyTransport);
