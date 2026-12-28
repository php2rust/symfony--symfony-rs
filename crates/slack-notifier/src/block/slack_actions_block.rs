//! Port of Symfony\Component\Notifier\Bridge\Slack\Block\SlackActionsBlock.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/slack-notifier Block/SlackActionsBlock.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::Result;

use super::{
    SlackBlockElementInterface, SlackBlockInterface, SlackButtonBlockElement, count,
    options_to_array, php_logic_exception, push, typed,
};

/// `final class SlackActionsBlock extends AbstractSlackBlock`.
#[derive(Debug, Clone)]
pub struct SlackActionsBlock {
    options: PhpArray,
}

impl SlackActionsBlock {
    /// `new SlackActionsBlock()`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            options: typed("actions"),
        }
    }

    /// `button($text, $url, $style, $value, $confirm)`.
    ///
    /// # Errors
    ///
    /// `\LogicException` when the block has 25 buttons already.
    pub fn button(
        &mut self,
        text: &str,
        url: Option<&str>,
        style: Option<&str>,
        value: Option<&str>,
        confirm: Option<PhpArray>,
    ) -> Result<&mut Self> {
        if 25 == count(&self.options, "elements") {
            return Err(php_logic_exception(
                "Maximum number of buttons should not exceed 25.",
            ));
        }

        let element = SlackButtonBlockElement::new(text, url, style, value, confirm);
        push(
            &mut self.options,
            "elements",
            Value::Array(element.to_array()),
        );
        Ok(self)
    }

    /// `id($id)`.
    pub fn id(&mut self, id: &str) -> &mut Self {
        self.options.insert("block_id", Value::from(id));
        self
    }
}

impl Default for SlackActionsBlock {
    fn default() -> Self {
        Self::new()
    }
}

options_to_array!(SlackActionsBlock, SlackBlockInterface);
