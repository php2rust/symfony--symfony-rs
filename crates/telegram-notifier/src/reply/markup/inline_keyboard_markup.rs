//! Port of Symfony\Component\Notifier\Bridge\Telegram\Reply\Markup\InlineKeyboardMarkup.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/telegram-notifier Reply/Markup/InlineKeyboardMarkup.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::AbstractTelegramReplyMarkup;
use super::button::{AbstractKeyboardButton, InlineKeyboardButton};

/// `final class InlineKeyboardMarkup extends AbstractTelegramReplyMarkup`.
#[derive(Debug, Clone, PartialEq)]
pub struct InlineKeyboardMarkup {
    options: PhpArray,
}

impl Default for InlineKeyboardMarkup {
    fn default() -> Self {
        Self::new()
    }
}

impl InlineKeyboardMarkup {
    /// `new InlineKeyboardMarkup()`.
    #[must_use]
    pub fn new() -> Self {
        let mut options = PhpArray::new();
        options.insert("inline_keyboard", Value::Array(PhpArray::new()));
        Self { options }
    }

    /// `inlineKeyboard($buttons)`: one more row of buttons.
    #[must_use]
    pub fn inline_keyboard(mut self, buttons: &[InlineKeyboardButton]) -> Self {
        let row = PhpArray::list(buttons.iter().map(|button| Value::Array(button.to_array())));
        push_row(&mut self.options, "inline_keyboard", row);
        self
    }
}

/// `$options[$key][] = $row`.
pub(crate) fn push_row(options: &mut PhpArray, key: &str, row: PhpArray) {
    let mut rows = match options.get(&key.into()) {
        Some(Value::Array(rows)) => rows.clone(),
        _ => PhpArray::new(),
    };
    let _ = rows.push(Value::Array(row));
    options.insert(key, Value::Array(rows));
}

impl AbstractTelegramReplyMarkup for InlineKeyboardMarkup {
    fn to_array(&self) -> PhpArray {
        self.options.clone()
    }
}
