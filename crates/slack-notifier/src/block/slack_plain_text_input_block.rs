//! Port of Symfony\Component\Notifier\Bridge\Slack\Block\SlackPlainTextInputBlock.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/slack-notifier Block/SlackPlainTextInputBlock.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::Result;

use super::{SlackBlockInterface, length_exception, options_to_array, typed};

const LABEL_LIMIT: usize = 150;
const ACTION_ID_LIMIT: usize = 255;
const PLACEHOLDER_LIMIT: usize = 150;

/// `final class SlackPlainTextInputBlock extends AbstractSlackBlock`.
#[derive(Debug, Clone)]
pub struct SlackPlainTextInputBlock {
    options: PhpArray,
}

impl SlackPlainTextInputBlock {
    /// `new SlackPlainTextInputBlock($labelText, $actionId,
    /// $placeholderText)`.
    ///
    /// # Errors
    ///
    /// PHP's own `LengthException` when a text is longer than its limit
    /// (150 bytes, 255 for the action ID).
    pub fn new(label_text: &str, action_id: &str, placeholder_text: Option<&str>) -> Result<Self> {
        let placeholder_text =
            placeholder_text.filter(|placeholder| !placeholder.is_empty() && *placeholder != "0");

        if label_text.len() > LABEL_LIMIT {
            return Err(length_exception(format!(
                "Maximum length for the label text is {LABEL_LIMIT} characters."
            )));
        }

        if action_id.len() > ACTION_ID_LIMIT {
            return Err(length_exception(format!(
                "Maximum length for the action ID is {ACTION_ID_LIMIT} characters."
            )));
        }

        if placeholder_text.is_some_and(|placeholder| placeholder.len() > PLACEHOLDER_LIMIT) {
            return Err(length_exception(format!(
                "Maximum length for the placeholder text is {PLACEHOLDER_LIMIT} characters."
            )));
        }

        let mut element = typed("plain_text_input");
        element.insert("action_id", Value::from(action_id));
        if let Some(placeholder_text) = placeholder_text {
            element.insert("placeholder", plain_text(placeholder_text));
        }

        let mut options = typed("input");
        options.insert("element", Value::Array(element));
        options.insert("label", plain_text(label_text));
        Ok(Self { options })
    }
}

/// `['type' => 'plain_text', 'text' => $text]`.
fn plain_text(text: &str) -> Value {
    let mut object = typed("plain_text");
    object.insert("text", Value::from(text));
    Value::Array(object)
}

options_to_array!(SlackPlainTextInputBlock, SlackBlockInterface);
