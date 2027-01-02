//! Port of Symfony\Component\Notifier\Bridge\Mattermost\MattermostTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mattermost-notifier MattermostTransport.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{ChatMessage, MessageInterface, SentMessage, SharedMessage};
use symfony_notifier::transport::http_support::{
    array, at, request, status_code, text, to_array, without_empty,
};
use symfony_notifier::transport::{
    AbstractTransport, SharedHttpClient, http_client, supports_with_options,
};
use symfony_notifier::{Error, Result};

use crate::MattermostOptions;

/// `final class MattermostTransport extends AbstractTransport`.
pub struct MattermostTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    token: String,
    channel: String,
    path: Option<String>,
}

impl std::fmt::Debug for MattermostTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MattermostTransport")
            .field("channel", &self.channel)
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl MattermostTransport {
    /// `MattermostTransport::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Mattermost\\MattermostTransport";

    /// `new MattermostTransport($token, $channel, $path, $client,
    /// $dispatcher)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(
        token: &str,
        channel: &str,
        path: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            token: token.to_owned(),
            channel: channel.to_owned(),
            path: path.map(str::to_owned),
        })
    }

    /// `getEndpoint()`: the host, port and path (Mattermost has no default
    /// host).
    fn get_endpoint(&self) -> String {
        let (host, port) = self.base.host_and_port();
        let mut endpoint = host.unwrap_or_default();
        if let Some(port) = port.filter(|&port| 0 != port) {
            endpoint = format!("{endpoint}:{port}");
        }
        endpoint.push_str(self.path.as_deref().unwrap_or_default());
        endpoint.trim_end_matches('/').to_owned()
    }

    fn dsn_string(&self) -> String {
        format!(
            "mattermost://{}?channel={}",
            self.get_endpoint(),
            self.channel
        )
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        supports_with_options::<ChatMessage, MattermostOptions>(message)
    }

    /// See <https://api.mattermost.com>.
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
        options.insert("message", Value::from(chat.subject()));
        // `$options['channel_id'] ??= $message->getRecipientId() ?: $this->channel`.
        if at(&options, "channel_id").is_null() {
            let channel_id = chat
                .recipient_id()
                .filter(|id| Value::from(id.as_str()).is_truthy())
                .unwrap_or_else(|| self.channel.clone());
            options.insert("channel_id", Value::from(channel_id));
        }

        let endpoint = format!(
            "{}://{}/api/v4/posts",
            self.base.http_scheme(),
            self.get_endpoint()
        );

        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("auth_bearer", Value::from(self.token.as_str())),
                ("json", Value::Array(without_empty(&options))),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Mattermost server.")?;

        if 201 != status_code {
            let result = to_array(&response)?;

            return Err(Error::http_transport(
                format!(
                    "Unable to post the Mattermost message: {} ({}).",
                    text(at(&result, "message")),
                    text(at(&result, "id"))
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

symfony_notifier::abstract_transport!(MattermostTransport);
