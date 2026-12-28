//! Port of Symfony\Component\Notifier\Bridge\Telegram\Reply\Markup\ReplyKeyboardRemove.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/telegram-notifier Reply/Markup/ReplyKeyboardRemove.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::AbstractTelegramReplyMarkup;

/// `final class ReplyKeyboardRemove extends AbstractTelegramReplyMarkup`.
#[derive(Debug, Clone, PartialEq)]
pub struct ReplyKeyboardRemove {
    options: PhpArray,
}

impl ReplyKeyboardRemove {
    /// `new ReplyKeyboardRemove($removeKeyboard, $selective)`.
    #[must_use]
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "upstream's two boolean constructor arguments"
    )]
    pub fn new(remove_keyboard: bool, selective: bool) -> Self {
        let mut options = PhpArray::new();
        options.insert("remove_keyboard", Value::Bool(remove_keyboard));
        options.insert("selective", Value::Bool(selective));
        Self { options }
    }
}

impl Default for ReplyKeyboardRemove {
    fn default() -> Self {
        Self::new(false, false)
    }
}

impl AbstractTelegramReplyMarkup for ReplyKeyboardRemove {
    fn to_array(&self) -> PhpArray {
        self.options.clone()
    }
}
