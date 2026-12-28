//! Port of Symfony\Component\Notifier\Bridge\Slack\SlackSentMessage.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/slack-notifier SlackSentMessage.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_notifier::Result;
use symfony_notifier::message::{ChatMessage, SentMessage, SharedMessage};

use crate::UpdateMessageSlackOptions;

/// The state `SlackSentMessage` adds to `SentMessage`.
#[derive(Debug)]
struct State {
    channel_id: String,
}

/// `final class SlackSentMessage extends SentMessage`: a
/// [`SentMessage`] that holds the channel id.
#[derive(Debug, Clone)]
pub struct SlackSentMessage(SentMessage);

impl SlackSentMessage {
    /// `SlackSentMessage::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Slack\\SlackSentMessage";

    /// `new SlackSentMessage($original, $transport, $channelId,
    /// $messageId)`.
    #[must_use]
    pub fn new(
        original: SharedMessage,
        transport: &str,
        channel_id: &str,
        message_id: &str,
    ) -> Self {
        let sent = SentMessage::with_subclass(
            original,
            transport,
            PhpArray::new(),
            Box::new(State {
                channel_id: channel_id.to_owned(),
            }),
        );
        sent.set_message_id(message_id);
        Self(sent)
    }

    /// `$sentMessage instanceof SlackSentMessage`: the Slack view of a
    /// sent message, when it is one.
    #[must_use]
    pub fn from_sent(sent: &SentMessage) -> Option<Self> {
        sent.subclass::<State>().map(|_| Self(sent.clone()))
    }

    /// The `SentMessage` itself.
    #[must_use]
    pub fn into_sent(self) -> SentMessage {
        self.0
    }

    /// `getChannelId()`.
    #[must_use]
    pub fn get_channel_id(&self) -> String {
        self.0
            .subclass::<State>()
            .map_or_else(String::new, |state| state.channel_id.clone())
    }

    /// `getUpdateMessage($subject, $options)`.
    ///
    /// # Errors
    ///
    /// `LogicException` when `$options['blocks']` holds more than 50
    /// blocks.
    pub fn get_update_message(&self, subject: &str, options: PhpArray) -> Result<ChatMessage> {
        let options = UpdateMessageSlackOptions::new(
            &self.get_channel_id(),
            &self.0.get_message_id().unwrap_or_default(),
            options,
        )?;
        Ok(ChatMessage::new(subject, Some(Arc::new(options))))
    }
}

impl std::ops::Deref for SlackSentMessage {
    type Target = SentMessage;

    fn deref(&self) -> &SentMessage {
        &self.0
    }
}
