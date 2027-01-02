//! Port of Symfony\Component\Notifier\Bridge\Slack\SlackOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/slack-notifier SlackOptions.php

use std::borrow::Cow;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::{Error, Notification, Result};

use crate::block::{SlackBlockInterface, SlackDividerBlock, SlackSectionBlock};

const MAX_SECTION_TEXT_LENGTH: usize = 3000;
const MAX_BLOCKS: usize = 50;

/// `class SlackOptions implements MessageOptionsInterface`, and its
/// subclass `UpdateMessageSlackOptions` (see
/// [`crate::UpdateMessageSlackOptions`]).
#[derive(Debug, Clone, Default)]
pub struct SlackOptions {
    options: PhpArray,
    /// `$this instanceof UpdateMessageSlackOptions`.
    update_message: bool,
}

/// `\count($options['blocks'] ?? [])`.
fn block_count(options: &PhpArray) -> usize {
    match options.get(&"blocks".into()) {
        Some(Value::Array(blocks)) => blocks.len(),
        Some(Value::Null) | None => 0,
        Some(_) => 1,
    }
}

fn too_many_blocks() -> Error {
    Error::logic(format!(
        "Maximum number of \"blocks\" has been reached ({MAX_BLOCKS})."
    ))
}

impl SlackOptions {
    /// `SlackOptions::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Slack\\SlackOptions";

    /// `new SlackOptions($options)`.
    ///
    /// # Errors
    ///
    /// `LogicException` when `$options['blocks']` holds more than 50
    /// blocks.
    pub fn new(options: PhpArray) -> Result<Self> {
        if block_count(&options) > MAX_BLOCKS {
            return Err(too_many_blocks());
        }

        Ok(Self {
            options,
            update_message: false,
        })
    }

    /// `new UpdateMessageSlackOptions(...)`: the parent constructor.
    pub(crate) fn update_message(options: PhpArray) -> Result<Self> {
        let mut options = Self::new(options)?;
        options.update_message = true;
        Ok(options)
    }

    /// `$options instanceof UpdateMessageSlackOptions`.
    #[must_use]
    pub const fn is_update_message(&self) -> bool {
        self.update_message
    }

    /// `SlackOptions::fromNotification($notification)`.
    #[must_use]
    pub fn from_notification(notification: &Notification) -> Self {
        // At most three blocks: the limit cannot be reached.
        let mut options = Self::default().icon_emoji(&notification.get_emoji());
        let mut subject = SlackSectionBlock::new();
        subject.text(&truncate(&notification.get_subject()), true, true, false);
        options.push_block(&subject);
        let content = notification.get_content();
        if !content.is_empty() && content != "0" {
            let mut block = SlackSectionBlock::new();
            block.text(&truncate(&content), true, true, false);
            options.push_block(&block);
        }
        let exception = notification.get_exception_as_string();
        if !exception.is_empty() && exception != "0" {
            options.push_block(&SlackDividerBlock::new());
            let mut block = SlackSectionBlock::new();
            block.text(&truncate(&exception), true, true, false);
            options.push_block(&block);
        }

        options
    }

    /// `$this->options['blocks'][] = $block->toArray()`.
    fn push_block(&mut self, block: &dyn SlackBlockInterface) {
        let mut blocks = match self.options.remove(&"blocks".into()) {
            Some(Value::Array(blocks)) => blocks,
            _ => PhpArray::new(),
        };
        let _ = blocks.push(Value::Array(block.to_array()));
        self.options.insert("blocks", Value::Array(blocks));
    }

    fn set(mut self, key: &str, value: Value) -> Self {
        self.options.insert(key, value);
        self
    }

    /// `recipient($id)`: the hook id (anything after
    /// `https://hooks.slack.com/services/`).
    #[must_use]
    pub fn recipient(self, id: &str) -> Self {
        self.set("recipient_id", Value::from(id))
    }

    /// `asUser($bool)`.
    #[must_use]
    #[expect(clippy::wrong_self_convention, reason = "PHP's asUser() builder")]
    pub fn as_user(self, bool: bool) -> Self {
        self.set("as_user", Value::Bool(bool))
    }

    /// `postAt($timestamp)`.
    #[must_use]
    pub fn post_at(self, timestamp: &php2rs_compatibility_tools::date::object::DateTime) -> Self {
        self.set("post_at", Value::Int(timestamp.get().get_timestamp()))
    }

    /// `block($block)`.
    ///
    /// # Errors
    ///
    /// `LogicException` when the options hold 50 blocks already.
    pub fn block(mut self, block: &dyn SlackBlockInterface) -> Result<Self> {
        if block_count(&self.options) >= MAX_BLOCKS {
            return Err(too_many_blocks());
        }

        self.push_block(block);
        Ok(self)
    }

    /// `iconEmoji($emoji)`.
    #[must_use]
    pub fn icon_emoji(self, emoji: &str) -> Self {
        self.set("icon_emoji", Value::from(emoji))
    }

    /// `iconUrl($url)`.
    #[must_use]
    pub fn icon_url(self, url: &str) -> Self {
        self.set("icon_url", Value::from(url))
    }

    /// `linkNames($bool)`.
    #[must_use]
    pub fn link_names(self, bool: bool) -> Self {
        self.set("link_names", Value::Bool(bool))
    }

    /// `mrkdwn($bool)`.
    #[must_use]
    pub fn mrkdwn(self, bool: bool) -> Self {
        self.set("mrkdwn", Value::Bool(bool))
    }

    /// `parse($parse)`.
    #[must_use]
    pub fn parse(self, parse: &str) -> Self {
        self.set("parse", Value::from(parse))
    }

    /// `unfurlLinks($bool)`.
    #[must_use]
    pub fn unfurl_links(self, bool: bool) -> Self {
        self.set("unfurl_links", Value::Bool(bool))
    }

    /// `unfurlMedia($bool)`.
    #[must_use]
    pub fn unfurl_media(self, bool: bool) -> Self {
        self.set("unfurl_media", Value::Bool(bool))
    }

    /// `username($username)`.
    #[must_use]
    pub fn username(self, username: &str) -> Self {
        self.set("username", Value::from(username))
    }

    /// `threadTs($threadTs)`.
    #[must_use]
    pub fn thread_ts(self, thread_ts: &str) -> Self {
        self.set("thread_ts", Value::from(thread_ts))
    }
}

impl MessageOptionsInterface for SlackOptions {
    fn to_array(&self) -> PhpArray {
        let mut options = self.options.clone();
        options.remove(&"recipient_id".into());
        options
    }

    fn recipient_id(&self) -> Option<String> {
        match self.options.get(&"recipient_id".into()) {
            None | Some(Value::Null) => None,
            Some(id) => Some(text(id)),
        }
    }

    fn class(&self) -> String {
        if self.update_message {
            crate::UpdateMessageSlackOptions::CLASS.to_owned()
        } else {
            Self::CLASS.to_owned()
        }
    }
}

/// `truncate($text)`: at most [`MAX_SECTION_TEXT_LENGTH`] characters.
fn truncate(text: &str) -> Cow<'_, str> {
    if text.chars().count() <= MAX_SECTION_TEXT_LENGTH {
        return Cow::Borrowed(text);
    }
    let mut truncated: String = text.chars().take(MAX_SECTION_TEXT_LENGTH - 1).collect();
    truncated.push('…');
    Cow::Owned(truncated)
}
