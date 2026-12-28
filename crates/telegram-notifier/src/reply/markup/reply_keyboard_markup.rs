//! Port of Symfony\Component\Notifier\Bridge\Telegram\Reply\Markup\ReplyKeyboardMarkup.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/telegram-notifier Reply/Markup/ReplyKeyboardMarkup.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::AbstractTelegramReplyMarkup;
use super::button::{AbstractKeyboardButton, KeyboardButton};
use super::inline_keyboard_markup::push_row;

/// `final class ReplyKeyboardMarkup extends AbstractTelegramReplyMarkup`.
#[derive(Debug, Clone, PartialEq)]
pub struct ReplyKeyboardMarkup {
    options: PhpArray,
}

impl Default for ReplyKeyboardMarkup {
    fn default() -> Self {
        Self::new()
    }
}

impl ReplyKeyboardMarkup {
    /// `new ReplyKeyboardMarkup()`.
    #[must_use]
    pub fn new() -> Self {
        let mut options = PhpArray::new();
        options.insert("keyboard", Value::Array(PhpArray::new()));
        Self { options }
    }

    /// `keyboard($buttons)`: one more row of buttons.
    #[must_use]
    pub fn keyboard(mut self, buttons: &[KeyboardButton]) -> Self {
        let row = PhpArray::list(buttons.iter().map(|button| Value::Array(button.to_array())));
        push_row(&mut self.options, "keyboard", row);
        self
    }

    /// `resizeKeyboard($bool)`.
    #[must_use]
    pub fn resize_keyboard(mut self, bool: bool) -> Self {
        self.options.insert("resize_keyboard", Value::Bool(bool));
        self
    }

    /// `oneTimeKeyboard($bool)`.
    #[must_use]
    pub fn one_time_keyboard(mut self, bool: bool) -> Self {
        self.options.insert("one_time_keyboard", Value::Bool(bool));
        self
    }

    /// `selective($bool)`.
    #[must_use]
    pub fn selective(mut self, bool: bool) -> Self {
        self.options.insert("selective", Value::Bool(bool));
        self
    }
}

impl AbstractTelegramReplyMarkup for ReplyKeyboardMarkup {
    fn to_array(&self) -> PhpArray {
        self.options.clone()
    }
}
