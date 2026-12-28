//! Port of Symfony\Component\Notifier\Bridge\Discord\DiscordTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/discord-notifier DiscordTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{ChatMessage, MessageInterface, SentMessage, SharedMessage};
use symfony_notifier::transport::http_support::{array, array_filter, request};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::DiscordOptions;

const HOST: &str = "discord.com";

const DECODING: &str = "Symfony\\Contracts\\HttpClient\\Exception\\DecodingExceptionInterface";

/// `final class DiscordTransport extends AbstractTransport`.
pub struct DiscordTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    token: String,
    webhook_id: String,
}

impl std::fmt::Debug for DiscordTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiscordTransport")
            .field("webhook_id", &self.webhook_id)
            .finish_non_exhaustive()
    }
}

impl DiscordTransport {
    /// `DiscordTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Discord\\DiscordTransport";

    /// `new DiscordTransport($token, $webhookId, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        token: &str,
        webhook_id: &str,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            token: token.to_owned(),
            webhook_id: webhook_id.to_owned(),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        format!(
            "discord://{}?webhook_id={}",
            self.get_endpoint(),
            self.webhook_id
        )
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<ChatMessage, DiscordOptions>(message)
    }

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

        let endpoint = format!(
            "{}://{}/api/webhooks/{}/{}",
            self.base.http_scheme(),
            self.get_endpoint(),
            self.webhook_id,
            self.token
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([("json", Value::Array(array_filter(&options)))]),
        )?;

        // Upstream throws without the previous exception: its message
        // would show the URL, which holds the token.
        let unreachable =
            || Error::http_transport("Could not reach the remote Discord server.", &response);
        let status_code = response.get_status_code().map_err(|_| unreachable())?;

        if 204 != status_code {
            let result = match response.to_array(false) {
                Ok(result) => result,
                Err(error) if error.is_a(DECODING) => {
                    return Err(Error::http_transport(
                        "Unable to post the Discord message: Invalid response.",
                        &response,
                    ));
                }
                Err(_) => return Err(unreachable()),
            };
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

symfony_notifier::abstract_transport!(DiscordTransport);
