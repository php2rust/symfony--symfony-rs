//! Port of Symfony\Component\Notifier\Bridge\RocketChat\RocketChatTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rocket-chat-notifier RocketChatTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{ChatMessage, MessageInterface, SentMessage, SharedMessage};
use symfony_notifier::transport::http_support::{array, array_filter, at, get, request, text};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::RocketChatOptions;

const HOST: &str = "rocketchat.com";

const DECODING: &str = "Symfony\\Contracts\\HttpClient\\Exception\\DecodingExceptionInterface";
const TRANSPORT: &str = "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";

/// `final class RocketChatTransport extends AbstractTransport`.
pub struct RocketChatTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    access_token: String,
    chat_channel: Option<String>,
}

impl std::fmt::Debug for RocketChatTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RocketChatTransport")
            .field("chat_channel", &self.chat_channel)
            .finish_non_exhaustive()
    }
}

impl RocketChatTransport {
    /// `RocketChatTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\RocketChat\\RocketChatTransport";

    /// `new RocketChatTransport($accessToken, $chatChannel, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        access_token: &str,
        chat_channel: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            access_token: access_token.to_owned(),
            chat_channel: chat_channel.map(str::to_owned),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "rocketchat://{}{}",
            self.get_endpoint(),
            self.chat_channel
                .as_deref()
                .map_or_else(String::new, |channel| format!("?channel={channel}"))
        )
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<ChatMessage, RocketChatOptions>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(chat) = message.downcast_ref::<ChatMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                ChatMessage::CLASS,
                message.class(),
            ));
        };

        let mut options = message
            .options()
            .map_or_else(PhpArray::new, |options| options.to_array());
        if options
            .get(&Key::from("channel"))
            .is_none_or(Value::is_null)
        {
            let channel = message
                .recipient_id()
                .filter(|id| !id.is_empty() && id != "0")
                .or_else(|| self.chat_channel.clone());
            options.insert("channel", channel.map_or(Value::Null, Value::from));
        }
        options.insert("text", Value::from(chat.subject()));

        let endpoint = format!(
            "{}://{}/hooks/{}",
            self.base.http_scheme(),
            self.get_endpoint(),
            self.access_token
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([("json", Value::Array(array_filter(&options)))]),
        )?;

        // No previous exception: its message holds the URL and the token.
        let reached = response.get_status_code().and_then(|status_code| {
            response
                .get_content(false)
                .map(|content| (status_code, content.to_string_lossy().into_owned()))
        });
        let (status_code, content) = match reached {
            Ok(reached) => reached,
            Err(error) if error.is_a(TRANSPORT) => {
                return Err(Error::http_transport(
                    "Could not reach the remote RocketChat server.",
                    &response,
                ));
            }
            Err(error) => return Err(Error::from_throwable(Box::new(error))),
        };

        if 200 != status_code {
            return Err(Error::http_transport(
                format!("Unable to post the RocketChat message: {content}."),
                &response,
            ));
        }

        let result = match response.to_array(false) {
            Ok(result) => result,
            Err(error) if error.is_a(DECODING) || error.is_a(TRANSPORT) => {
                return Err(Error::http_transport(
                    "Unable to post the RocketChat message: Invalid response.",
                    &response,
                )
                .with_code(status_code));
            }
            Err(error) => return Err(Error::from_throwable(Box::new(error))),
        };

        if !at(&result, "success").is_truthy() {
            return Err(Error::http_transport(
                format!(
                    "Unable to post the RocketChat message: {}.",
                    text(at(&result, "error"))
                ),
                &response,
            ));
        }

        let sent_message = SentMessage::new(message.clone(), self.dsn_string(), PhpArray::new());

        let id = get(at(&result, "message"), "_id");
        if !id.is_null() {
            sent_message.set_message_id(&text(id));
        }

        Ok(sent_message)
    }
}

symfony_notifier::abstract_transport!(RocketChatTransport);
