//! Port of Symfony\Component\Notifier\Bridge\Discord\DiscordBotTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/discord-notifier DiscordBotTransport.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{ChatMessage, MessageInterface, SentMessage, SharedMessage};
use symfony_notifier::transport::http_support::{
    array, array_filter, request, status_code, to_array,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

use crate::DiscordOptions;

const HOST: &str = "discord.com";

/// `final class DiscordBotTransport extends AbstractTransport`.
pub struct DiscordBotTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    token: String,
}

impl std::fmt::Debug for DiscordBotTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiscordBotTransport")
            .finish_non_exhaustive()
    }
}

impl DiscordBotTransport {
    /// `DiscordBotTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Discord\\DiscordBotTransport";

    /// `new DiscordBotTransport($token, $client, $dispatcher)`.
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
        format!("discord+bot://{}", self.get_endpoint())
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        message.downcast_ref::<ChatMessage>().is_some()
            && message
                .options()
                .is_some_and(|options| (&*options as &dyn Any).is::<DiscordOptions>())
    }

    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        if message.downcast_ref::<ChatMessage>().is_none() {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                ChatMessage::CLASS,
                message.class(),
            ));
        }

        let Some(channel_id) = message.options().and_then(|o| o.recipient_id()) else {
            return Err(Error::logic(
                "Missing configured recipient id on Discord message.",
            ));
        };
        if matches!(channel_id.as_str(), "." | "..") {
            return Err(Error::invalid_argument(format!(
                "\"{channel_id}\" is not a valid recipient id."
            )));
        }

        let mut options = message
            .options()
            .map_or_else(PhpArray::new, |o| o.to_array());
        options.insert("content", Value::from(message.subject()));

        let endpoint = format!(
            "{}://{}/api/channels/{}/messages",
            self.base.http_scheme(),
            self.get_endpoint(),
            String::from_utf8_lossy(&php2rs_compatibility_tools::value::url::rawurlencode(
                channel_id.as_bytes()
            ))
        );
        let headers = array([("Authorization", Value::from(format!("Bot {}", self.token)))]);
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("headers", Value::Array(headers)),
                ("json", Value::Array(array_filter(&options))),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Discord server.")?;

        if 200 != status_code {
            let result = to_array(&response)?;
            return Err(crate::errors::error(
                status_code,
                &result,
                &message.subject(),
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

symfony_notifier::abstract_transport!(DiscordBotTransport);
