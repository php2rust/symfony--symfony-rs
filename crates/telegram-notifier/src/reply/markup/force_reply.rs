//! Port of Symfony\Component\Notifier\Bridge\Telegram\Reply\Markup\ForceReply.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/telegram-notifier Reply/Markup/ForceReply.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::AbstractTelegramReplyMarkup;

/// `final class ForceReply extends AbstractTelegramReplyMarkup`.
#[derive(Debug, Clone, PartialEq)]
pub struct ForceReply {
    options: PhpArray,
}

impl ForceReply {
    /// `new ForceReply($forceReply, $selective)`.
    #[must_use]
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "upstream's two boolean constructor arguments"
    )]
    pub fn new(force_reply: bool, selective: bool) -> Self {
        let mut options = PhpArray::new();
        options.insert("force_reply", Value::Bool(force_reply));
        options.insert("selective", Value::Bool(selective));
        Self { options }
    }
}

impl Default for ForceReply {
    fn default() -> Self {
        Self::new(false, false)
    }
}

impl AbstractTelegramReplyMarkup for ForceReply {
    fn to_array(&self) -> PhpArray {
        self.options.clone()
    }
}
