//! Port of Symfony\Component\Notifier\Bridge\Telegram\Reply\Markup\Button\InlineKeyboardButton.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/telegram-notifier Reply/Markup/Button/InlineKeyboardButton.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::AbstractKeyboardButton;

/// `final class InlineKeyboardButton extends AbstractKeyboardButton`.
#[derive(Debug, Clone, PartialEq)]
pub struct InlineKeyboardButton {
    options: PhpArray,
}

/// `$options[$outer][$inner] = $value` (a non-array `$outer` is replaced).
pub(crate) fn set_nested(options: &mut PhpArray, outer: &str, inner: &str, value: Value) {
    let mut nested = match options.get(&outer.into()) {
        Some(Value::Array(nested)) => nested.clone(),
        _ => PhpArray::new(),
    };
    nested.insert(inner, value);
    options.insert(outer, Value::Array(nested));
}

impl Default for InlineKeyboardButton {
    fn default() -> Self {
        Self::new("")
    }
}

impl InlineKeyboardButton {
    /// `new InlineKeyboardButton($text)`.
    #[must_use]
    pub fn new(text: &str) -> Self {
        let mut options = PhpArray::new();
        options.insert("text", Value::from(text));
        Self { options }
    }

    /// `url($url)`.
    #[must_use]
    pub fn url(mut self, url: &str) -> Self {
        self.options.insert("url", Value::from(url));
        self
    }

    /// `loginUrl($url)`.
    #[must_use]
    pub fn login_url(mut self, url: &str) -> Self {
        set_nested(&mut self.options, "login_url", "url", Value::from(url));
        self
    }

    /// `loginUrlForwardText($text)`.
    #[must_use]
    pub fn login_url_forward_text(mut self, text: &str) -> Self {
        set_nested(
            &mut self.options,
            "login_url",
            "forward_text",
            Value::from(text),
        );
        self
    }

    /// `requestWriteAccess($bool)`.
    #[must_use]
    pub fn request_write_access(mut self, bool: bool) -> Self {
        set_nested(
            &mut self.options,
            "login_url",
            "request_write_access",
            Value::Bool(bool),
        );
        self
    }

    /// `callbackData($data)`.
    #[must_use]
    pub fn callback_data(mut self, data: &str) -> Self {
        self.options.insert("callback_data", Value::from(data));
        self
    }

    /// `switchInlineQuery($query)`.
    #[must_use]
    pub fn switch_inline_query(mut self, query: &str) -> Self {
        self.options
            .insert("switch_inline_query", Value::from(query));
        self
    }

    /// `payButton($bool)`.
    #[must_use]
    pub fn pay_button(mut self, bool: bool) -> Self {
        self.options.insert("pay", Value::Bool(bool));
        self
    }
}

impl AbstractKeyboardButton for InlineKeyboardButton {
    fn to_array(&self) -> PhpArray {
        self.options.clone()
    }
}
