//! Port of Symfony\Component\Notifier\Bridge\Slack\Block\SlackButtonBlockElement.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/slack-notifier Block/SlackButtonBlockElement.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::{SlackBlockElementInterface, options_to_array, text_object, typed};

/// `final class SlackButtonBlockElement extends AbstractSlackBlockElement`.
#[derive(Debug, Clone)]
pub struct SlackButtonBlockElement {
    options: PhpArray,
}

/// `if ($string)`.
fn truthy(value: Option<&str>) -> Option<&str> {
    value.filter(|value| !value.is_empty() && *value != "0")
}

impl SlackButtonBlockElement {
    /// `new SlackButtonBlockElement($text, $url, $style, $value, $confirm)`.
    #[must_use]
    pub fn new(
        text: &str,
        url: Option<&str>,
        style: Option<&str>,
        value: Option<&str>,
        confirm: Option<PhpArray>,
    ) -> Self {
        let mut options = typed("button");
        let mut text = text_object(text, false, true, false);
        text.remove(&"emoji".into());
        options.insert("text", Value::Array(text));

        if let Some(url) = truthy(url) {
            options.insert("url", Value::from(url));
        }
        if let Some(style) = truthy(style) {
            // primary or danger
            options.insert("style", Value::from(style));
        }
        if let Some(value) = value.filter(|value| !value.is_empty()) {
            options.insert("value", Value::from(value));
        }
        if let Some(confirm) = confirm.filter(|confirm| !confirm.is_empty()) {
            options.insert("confirm", Value::Array(confirm));
        }

        Self { options }
    }
}

options_to_array!(SlackButtonBlockElement, SlackBlockElementInterface);
