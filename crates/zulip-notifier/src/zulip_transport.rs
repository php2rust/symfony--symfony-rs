//! Port of Symfony\Component\Notifier\Bridge\Zulip\ZulipTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/zulip-notifier ZulipTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::exception::Class;
use symfony_notifier::message::{ChatMessage, MessageInterface, SentMessage, SharedMessage};
use symfony_notifier::transport::http_support::{
    array, at, auth_basic, request, status_code, text, to_array,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::ZulipOptions;

/// `AbstractTransport::HOST`: the transport has no host of its own.
const HOST: &str = "localhost";

/// `final class ZulipTransport extends AbstractTransport`.
pub struct ZulipTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    email: String,
    token: String,
    channel: String,
}

impl std::fmt::Debug for ZulipTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ZulipTransport")
            .field("email", &self.email)
            .field("channel", &self.channel)
            .finish_non_exhaustive()
    }
}

/// PHP's `empty($value)` for an option value.
fn empty(value: Option<&Value>) -> bool {
    value.is_none_or(|value| !value.is_truthy())
}

impl ZulipTransport {
    /// `ZulipTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Zulip\\ZulipTransport";

    /// `new ZulipTransport($email, $token, $channel, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        email: &str,
        token: &str,
        channel: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            email: email.to_owned(),
            token: token.to_owned(),
            channel: channel.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!("zulip://{}?channel={}", self.get_endpoint(), self.channel)
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<ChatMessage, ZulipOptions>(message)
    }

    /// See <https://zulipchat.com/api/send-message>.
    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        if message.downcast_ref::<ChatMessage>().is_none() {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                ChatMessage::CLASS,
                message.class(),
            ));
        }

        let mut options = message
            .options()
            .map_or_else(PhpArray::new, |o| o.to_array());
        options.insert("content", Value::from(message.subject()));

        let recipient_id = message.recipient_id();
        if recipient_id.is_none() && empty(options.get(&Key::from("topic"))) {
            return Err(Error::new(
                Class::Logic,
                format!(
                    "The \"{}\" transport requires a topic when posting to streams.",
                    Self::CLASS
                ),
            ));
        }

        if let Some(recipient_id) = recipient_id {
            options.insert("type", Value::from("private"));
            options.insert("to", Value::from(recipient_id));
        } else {
            options.insert("type", Value::from("stream"));
            options.insert("to", Value::from(self.channel.as_str()));
        }

        let endpoint = format!(
            "{}://{}/api/v1/messages",
            self.base.http_scheme(),
            self.get_endpoint()
        );

        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("auth_basic", auth_basic(&self.email, &self.token)),
                ("body", Value::Array(options)),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Zulip server.")?;

        if 200 != status_code {
            let result = to_array(&response)?;

            return Err(Error::http_transport(
                format!(
                    "Unable to post the Zulip message: \"{}\" ({}).",
                    text(at(&result, "msg")),
                    text(at(&result, "code"))
                ),
                &response,
            ));
        }

        let success = to_array(&response)?;

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());
        sent_message.set_message_id(&text(at(&success, "id")));

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(ZulipTransport);
