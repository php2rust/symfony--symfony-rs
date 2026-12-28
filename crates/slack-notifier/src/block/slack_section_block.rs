//! Port of Symfony\Component\Notifier\Bridge\Slack\Block\SlackSectionBlock.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/slack-notifier Block/SlackSectionBlock.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::Result;

use super::{
    SlackBlockElementInterface, SlackBlockInterface, count, options_to_array, php_logic_exception,
    push, text_object, typed,
};

/// `final class SlackSectionBlock extends AbstractSlackBlock`.
#[derive(Debug, Clone)]
pub struct SlackSectionBlock {
    options: PhpArray,
}

impl SlackSectionBlock {
    /// `new SlackSectionBlock()`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            options: typed("section"),
        }
    }

    /// `text($text, $markdown, $emoji, $verbatim)`.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "the PHP signature: $markdown, $emoji, $verbatim"
    )]
    pub fn text(&mut self, text: &str, markdown: bool, emoji: bool, verbatim: bool) -> &mut Self {
        self.options.insert(
            "text",
            Value::Array(text_object(text, markdown, emoji, verbatim)),
        );
        self
    }

    /// `field($text, $markdown, $emoji, $verbatim)`.
    ///
    /// # Errors
    ///
    /// `\LogicException` when the block has 10 fields already.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "the PHP signature: $markdown, $emoji, $verbatim"
    )]
    pub fn field(
        &mut self,
        text: &str,
        markdown: bool,
        emoji: bool,
        verbatim: bool,
    ) -> Result<&mut Self> {
        if 10 == count(&self.options, "fields") {
            return Err(php_logic_exception(
                "Maximum number of fields should not exceed 10.",
            ));
        }

        let field = text_object(text, markdown, emoji, verbatim);
        push(&mut self.options, "fields", Value::Array(field));
        Ok(self)
    }

    /// `accessory($element)`.
    pub fn accessory(&mut self, element: &dyn SlackBlockElementInterface) -> &mut Self {
        self.options
            .insert("accessory", Value::Array(element.to_array()));
        self
    }
}

impl Default for SlackSectionBlock {
    fn default() -> Self {
        Self::new()
    }
}

options_to_array!(SlackSectionBlock, SlackBlockInterface);
