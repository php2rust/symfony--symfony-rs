//! Port of Symfony\Component\Notifier\Bridge\Telegram\Reply\Markup\Button\KeyboardButton.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/telegram-notifier Reply/Markup/Button/KeyboardButton.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::AbstractKeyboardButton;
use super::inline_keyboard_button::set_nested;

/// `final class KeyboardButton extends AbstractKeyboardButton`.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyboardButton {
    options: PhpArray,
}

impl KeyboardButton {
    /// `new KeyboardButton($text)`.
    #[must_use]
    pub fn new(text: &str) -> Self {
        let mut options = PhpArray::new();
        options.insert("text", Value::from(text));
        Self { options }
    }

    /// `requestContact($bool)`.
    #[must_use]
    pub fn request_contact(mut self, bool: bool) -> Self {
        self.options.insert("request_contact", Value::Bool(bool));
        self
    }

    /// `requestLocation($bool)`.
    #[must_use]
    pub fn request_location(mut self, bool: bool) -> Self {
        self.options.insert("request_location", Value::Bool(bool));
        self
    }

    /// `requestPollType($type)`: upstream writes `request_contact.type`.
    /// After `requestContact(true)`, PHP throws "Cannot use a scalar value
    /// as an array"; here the boolean is replaced by the array.
    #[must_use]
    pub fn request_poll_type(mut self, r#type: &str) -> Self {
        set_nested(
            &mut self.options,
            "request_contact",
            "type",
            Value::from(r#type),
        );
        self
    }
}

impl AbstractKeyboardButton for KeyboardButton {
    fn to_array(&self) -> PhpArray {
        self.options.clone()
    }
}
