//! Port of Symfony\Component\Notifier\Bridge\Slack\UpdateMessageSlackOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/slack-notifier UpdateMessageSlackOptions.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::Result;

use crate::SlackOptions;

/// `final class UpdateMessageSlackOptions extends SlackOptions`: its
/// instances are [`SlackOptions`] values whose
/// [`SlackOptions::is_update_message`] is true.
#[derive(Debug, Clone, Copy)]
pub struct UpdateMessageSlackOptions;

impl UpdateMessageSlackOptions {
    /// `UpdateMessageSlackOptions::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Slack\\UpdateMessageSlackOptions";

    /// `new UpdateMessageSlackOptions($channelId, $messageId, $options)`.
    ///
    /// # Errors
    ///
    /// `LogicException` when `$options['blocks']` holds more than 50
    /// blocks.
    #[expect(
        clippy::new_ret_no_self,
        reason = "a PHP subclass instance is a SlackOptions value here"
    )]
    pub fn new(channel_id: &str, message_id: &str, mut options: PhpArray) -> Result<SlackOptions> {
        options.insert("channel", Value::from(channel_id));
        options.insert("ts", Value::from(message_id));
        SlackOptions::update_message(options)
    }
}
