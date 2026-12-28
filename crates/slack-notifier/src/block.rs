//! Port of the Slack bridge's `Block\` interfaces and base classes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/slack-notifier Block/SlackBlockInterface.php Block/SlackBlockElementInterface.php Block/AbstractSlackBlock.php Block/AbstractSlackBlockElement.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::Error;

pub mod slack_actions_block;
pub mod slack_button_block_element;
pub mod slack_context_block;
pub mod slack_divider_block;
pub mod slack_header_block;
pub mod slack_image_block;
pub mod slack_image_block_element;
pub mod slack_plain_text_input_block;
pub mod slack_section_block;

pub use slack_actions_block::SlackActionsBlock;
pub use slack_button_block_element::SlackButtonBlockElement;
pub use slack_context_block::SlackContextBlock;
pub use slack_divider_block::SlackDividerBlock;
pub use slack_header_block::SlackHeaderBlock;
pub use slack_image_block::SlackImageBlock;
pub use slack_image_block_element::SlackImageBlockElement;
pub use slack_plain_text_input_block::SlackPlainTextInputBlock;
pub use slack_section_block::SlackSectionBlock;

/// `interface SlackBlockInterface`.
pub trait SlackBlockInterface: std::fmt::Debug + Send + Sync {
    /// `toArray()`.
    fn to_array(&self) -> PhpArray;
}

/// `interface SlackBlockElementInterface`.
pub trait SlackBlockElementInterface: std::fmt::Debug + Send + Sync {
    /// `toArray()`.
    fn to_array(&self) -> PhpArray;
}

/// `throw new \LogicException($message)`: PHP's own `LogicException`,
/// not the notifier's.
pub(crate) fn php_logic_exception(message: impl Into<String>) -> Error {
    Error::other(
        vec![
            "LogicException".to_owned(),
            "Exception".to_owned(),
            "Throwable".to_owned(),
        ],
        message,
    )
}

/// `throw new \LengthException($message)`: PHP's own `LengthException`,
/// not the notifier's.
pub(crate) fn length_exception(message: impl Into<String>) -> Error {
    Error::other(
        vec![
            "LengthException".to_owned(),
            "LogicException".to_owned(),
            "Exception".to_owned(),
            "Throwable".to_owned(),
        ],
        message,
    )
}

/// `\count($array[$key] ?? [])`.
pub(crate) fn count(array: &PhpArray, key: &str) -> usize {
    match array.get(&key.into()) {
        Some(Value::Array(items)) => items.len(),
        Some(Value::Null) | None => 0,
        Some(_) => 1,
    }
}

/// `$array[$key][] = $item`.
pub(crate) fn push(array: &mut PhpArray, key: &str, item: Value) {
    let mut items = match array.remove(&key.into()) {
        Some(Value::Array(items)) => items,
        _ => PhpArray::new(),
    };
    let _ = items.push(item);
    array.insert(key, Value::Array(items));
}

/// `['type' => $markdown ? 'mrkdwn' : 'plain_text', 'text' => $text]`
/// plus `verbatim` (markdown) or `emoji` (plain text).
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the PHP signature: $markdown, $emoji, $verbatim"
)]
pub(crate) fn text_object(text: &str, markdown: bool, emoji: bool, verbatim: bool) -> PhpArray {
    let mut element = PhpArray::new();
    element.insert(
        "type",
        Value::from(if markdown { "mrkdwn" } else { "plain_text" }),
    );
    element.insert("text", Value::from(text));
    // verbatim is only available for markdown
    if markdown {
        element.insert("verbatim", Value::Bool(verbatim));
    } else {
        element.insert("emoji", Value::Bool(emoji));
    }
    element
}

/// `['type' => 'image', 'image_url' => $url, 'alt_text' => $text]`.
pub(crate) fn image_object(url: &str, text: &str) -> PhpArray {
    let mut image = PhpArray::new();
    image.insert("type", Value::from("image"));
    image.insert("image_url", Value::from(url));
    image.insert("alt_text", Value::from(text));
    image
}

/// `['type' => $type]`.
pub(crate) fn typed(r#type: &str) -> PhpArray {
    let mut options = PhpArray::new();
    options.insert("type", Value::from(r#type));
    options
}

/// The `toArray()` of a block or element that keeps its `$options`.
macro_rules! options_to_array {
    ($ty:ty, $iface:path) => {
        impl $iface for $ty {
            fn to_array(&self) -> php2rs_compatibility_tools::value::PhpArray {
                self.options.clone()
            }
        }
    };
}
pub(crate) use options_to_array;
