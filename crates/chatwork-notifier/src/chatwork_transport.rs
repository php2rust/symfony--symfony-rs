//! Port of Symfony\Component\Notifier\Bridge\Chatwork\ChatworkTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/chatwork-notifier ChatworkTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{ChatMessage, MessageInterface, SentMessage, SharedMessage};
use symfony_notifier::transport::http_support::{array, at, request, status_code, text, to_array};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::{ChatworkMessageBodyBuilder, ChatworkOptions};

const HOST: &str = "api.chatwork.com";

/// `class ChatworkTransport extends AbstractTransport`.
pub struct ChatworkTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    api_token: String,
    room_id: String,
}

impl std::fmt::Debug for ChatworkTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChatworkTransport")
            .field("room_id", &self.room_id)
            .finish_non_exhaustive()
    }
}

impl ChatworkTransport {
    /// `ChatworkTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Chatwork\\ChatworkTransport";

    /// `new ChatworkTransport($apiToken, $roomId, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        api_token: &str,
        room_id: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            api_token: api_token.to_owned(),
            room_id: room_id.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "chatwork://{}?room_id={}",
            self.get_endpoint(),
            self.room_id
        )
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<ChatMessage, ChatworkOptions>(message)
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        if message.downcast_ref::<ChatMessage>().is_none() {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                ChatMessage::CLASS,
                message.class(),
            ));
        }

        let options = message
            .options()
            .map_or_else(PhpArray::new, |o| o.to_array());
        let mut body_builder = ChatworkMessageBodyBuilder::default();
        if let Some(to) = options.get(&Key::from("to")) {
            body_builder = body_builder.to(to.clone());
        }
        if let Some(self_unread) = options.get(&Key::from("selfUnread")) {
            body_builder = body_builder.self_unread(self_unread.is_truthy());
        }
        let message_body = body_builder.body(&message.subject()).get_message_body();

        let endpoint = format!(
            "{}://{}/v2/rooms/{}/messages",
            self.base.http_scheme(),
            self.get_endpoint(),
            self.room_id
        );
        let mut headers = PhpArray::new();
        headers.insert("X-ChatWorkToken", Value::from(self.api_token.as_str()));
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("body", Value::Array(message_body)),
                ("headers", Value::Array(headers)),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Chatwork server.")?;

        if 200 != status_code {
            let original_content = message.subject();
            let result = to_array(&response)?;
            let errors = match at(&result, "errors") {
                Value::Array(errors) => errors.values().map(text).collect::<Vec<_>>().join(", "),
                _ => String::new(),
            };
            return Err(Error::http_transport(
                format!(
                    "Unable to post the Chatwork message: \"{original_content}\" ({status_code}: {errors})."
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

symfony_notifier::abstract_transport!(ChatworkTransport);
