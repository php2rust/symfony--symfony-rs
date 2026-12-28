//! Port of Symfony\Component\Notifier\Bridge\Slack\SlackTransport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/slack-notifier SlackTransport.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::message::{
    ChatMessage, MessageInterface, MessageOptionsInterface, SentMessage, SharedMessage,
};
use symfony_notifier::transport::http_support::{
    array, at, content, http_build_query, preg_match, request, status_code, text, to_array,
};
use symfony_notifier::transport::{AbstractTransport, SharedHttpClient, http_client};
use symfony_notifier::{Error, Result};

use crate::{SlackOptions, SlackSentMessage};

const HOST: &str = "slack.com";

/// `final class SlackTransport extends AbstractTransport`.
pub struct SlackTransport {
    base: AbstractTransport,
    client: SharedHttpClient,
    access_token: String,
    channel: Option<String>,
}

impl std::fmt::Debug for SlackTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SlackTransport")
            .field("channel", &self.channel)
            .finish_non_exhaustive()
    }
}

/// `array_filter($options, fn ($value) => !\in_array($value, ['', [], null], true))`.
fn filter_empty(options: &PhpArray) -> PhpArray {
    let mut filtered = PhpArray::new();
    for (key, value) in options.iter() {
        let empty = match value {
            Value::Null => true,
            Value::String(string) => string.is_empty(),
            Value::Array(array) => array.is_empty(),
            _ => false,
        };
        if !empty {
            filtered.insert(key.clone(), value.clone());
        }
    }
    filtered
}

/// `$options instanceof SlackOptions`.
fn is_slack_options(options: &dyn MessageOptionsInterface) -> bool {
    (options as &dyn Any).is::<SlackOptions>()
}

impl SlackTransport {
    /// `SlackTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Slack\\SlackTransport";

    /// `new SlackTransport($accessToken, $channel, $client, $dispatcher)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the token is not a Slack token;
    /// what `HttpClient::create()` throws when no client is given.
    pub fn new(
        access_token: &str,
        channel: Option<&str>,
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Result<Self> {
        if !preg_match("/^xox(b-|p-|a-2)/", access_token)? {
            return Err(Error::invalid_argument(
                "A valid Slack token needs to start with \"xoxb-\", \"xoxp-\" or \"xoxa-2\". See https://api.slack.com/authentication/token-types for further information.",
            ));
        }

        Ok(Self {
            base: AbstractTransport::new(dispatcher),
            client: http_client(client)?,
            access_token: access_token.to_owned(),
            channel: channel.map(str::to_owned),
        })
    }

    fn get_endpoint(&self) -> String {
        self.base.endpoint(HOST)
    }

    fn dsn_string(&self) -> String {
        let query = match self.channel.as_deref() {
            Some(channel) if !channel.is_empty() && channel != "0" => {
                format!(
                    "?{}",
                    http_build_query(&array([("channel", Value::from(channel))]))
                )
            }
            _ => String::new(),
        };
        format!("slack://{}{query}", self.get_endpoint())
    }

    fn supports_message(message: &dyn MessageInterface) -> bool {
        message.downcast_ref::<ChatMessage>().is_some()
            && message
                .options()
                .is_none_or(|options| is_slack_options(&*options))
    }

    /// `doSend($message)`: see <https://api.slack.com/methods/chat.postMessage>.
    fn do_send(&self, message: &SharedMessage) -> Result<SentMessage> {
        let Some(chat) = message.downcast_ref::<ChatMessage>() else {
            return Err(Error::unsupported_message_type(
                Self::CLASS,
                ChatMessage::CLASS,
                message.class(),
            ));
        };

        let given = message.options();
        let mut options = match &given {
            Some(options) => options.to_array(),
            None => chat
                .get_notification()
                .map_or_else(PhpArray::new, |notification| {
                    SlackOptions::from_notification(&notification).to_array()
                }),
        };
        if options.get(&"channel".into()).is_none_or(Value::is_null) {
            let channel = match message.recipient_id() {
                Some(recipient) if !recipient.is_empty() && recipient != "0" => {
                    Value::from(recipient.as_str())
                }
                _ => self.channel.as_deref().map_or(Value::Null, Value::from),
            };
            options.insert("channel", channel);
        }
        options.insert("text", Value::from(message.subject()));

        let update_message = given.as_ref().is_some_and(|options| {
            (&**options as &dyn Any)
                .downcast_ref::<SlackOptions>()
                .is_some_and(SlackOptions::is_update_message)
        });
        let api_method = if options.get(&"post_at".into()).is_some() {
            "chat.scheduleMessage"
        } else if update_message {
            "chat.update"
        } else {
            "chat.postMessage"
        };

        let endpoint = format!(
            "{}://{}/api/{api_method}",
            self.base.http_scheme(),
            self.get_endpoint()
        );
        let response = request(
            &self.client,
            "POST",
            &endpoint,
            array([
                ("json", Value::Array(filter_empty(&options))),
                ("auth_bearer", Value::from(self.access_token.as_str())),
                (
                    "headers",
                    Value::Array(array([(
                        "Content-Type",
                        Value::from("application/json; charset=utf-8"),
                    )])),
                ),
            ]),
        )?;

        let status_code = status_code(&response, "Could not reach the remote Slack server.")?;

        if 200 != status_code {
            return Err(Error::http_transport(
                format!(
                    "Unable to post the Slack message: \"{}\".",
                    content(&response)?
                ),
                &response,
            ));
        }

        let result = to_array(&response)?;
        if !at(&result, "ok").is_truthy() {
            let errors = match result.get(&"errors".into()) {
                None | Some(Value::Null) => String::new(),
                Some(Value::Array(errors)) => format!(
                    " ({})",
                    errors.values().map(text).collect::<Vec<_>>().join("|")
                ),
                Some(errors) => format!(" ({})", text(errors)),
            };
            return Err(Error::http_transport(
                format!(
                    "Unable to post the Slack message: \"{}\"{errors}.",
                    text(at(&result, "error"))
                ),
                &response,
            ));
        }

        Ok(SlackSentMessage::new(
            message.clone(),
            &self.dsn_string(),
            &text(at(&result, "channel")),
            &text(at(&result, "ts")),
        )
        .into_sent())
    }
}

symfony_notifier::abstract_transport!(SlackTransport);
