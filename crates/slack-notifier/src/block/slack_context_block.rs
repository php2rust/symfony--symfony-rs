//! Port of Symfony\Component\Notifier\Bridge\Slack\Block\SlackContextBlock.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/slack-notifier Block/SlackContextBlock.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::Result;

use super::{
    SlackBlockInterface, count, image_object, options_to_array, php_logic_exception, push,
    text_object, typed,
};

const ELEMENT_LIMIT: usize = 10;

/// `final class SlackContextBlock extends AbstractSlackBlock`.
#[derive(Debug, Clone)]
pub struct SlackContextBlock {
    options: PhpArray,
}

impl SlackContextBlock {
    /// `new SlackContextBlock()`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            options: typed("context"),
        }
    }

    fn check_limit(&self) -> Result<()> {
        if ELEMENT_LIMIT == count(&self.options, "elements") {
            return Err(php_logic_exception(format!(
                "Maximum number of elements should not exceed {ELEMENT_LIMIT}."
            )));
        }
        Ok(())
    }

    /// `text($text, $markdown, $emoji, $verbatim)`.
    ///
    /// # Errors
    ///
    /// `\LogicException` when the block has 10 elements already.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "the PHP signature: $markdown, $emoji, $verbatim"
    )]
    pub fn text(
        &mut self,
        text: &str,
        markdown: bool,
        emoji: bool,
        verbatim: bool,
    ) -> Result<&mut Self> {
        self.check_limit()?;
        let element = text_object(text, markdown, emoji, verbatim);
        push(&mut self.options, "elements", Value::Array(element));
        Ok(self)
    }

    /// `image($url, $text)`.
    ///
    /// # Errors
    ///
    /// `\LogicException` when the block has 10 elements already.
    pub fn image(&mut self, url: &str, text: &str) -> Result<&mut Self> {
        self.check_limit()?;
        push(
            &mut self.options,
            "elements",
            Value::Array(image_object(url, text)),
        );
        Ok(self)
    }

    /// `id($id)`.
    pub fn id(&mut self, id: &str) -> &mut Self {
        self.options.insert("block_id", Value::from(id));
        self
    }
}

impl Default for SlackContextBlock {
    fn default() -> Self {
        Self::new()
    }
}

options_to_array!(SlackContextBlock, SlackBlockInterface);
