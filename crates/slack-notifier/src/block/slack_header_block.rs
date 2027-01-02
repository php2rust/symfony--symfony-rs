//! Port of Symfony\Component\Notifier\Bridge\Slack\Block\SlackHeaderBlock.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/slack-notifier Block/SlackHeaderBlock.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::exception::Class;
use symfony_notifier::{Error, Result};

use super::{SlackBlockInterface, options_to_array, text_object, typed};

const TEXT_LIMIT: usize = 150;
const ID_LIMIT: usize = 255;

/// `final class SlackHeaderBlock extends AbstractSlackBlock`.
#[derive(Debug, Clone)]
pub struct SlackHeaderBlock {
    options: PhpArray,
}

impl SlackHeaderBlock {
    /// `new SlackHeaderBlock($text)`.
    ///
    /// # Errors
    ///
    /// `LengthException` when the text is longer than 150 characters.
    pub fn new(text: &str) -> Result<Self> {
        if text.chars().count() > TEXT_LIMIT {
            return Err(Error::new(
                Class::Length,
                format!("Maximum length for the text is {TEXT_LIMIT} characters."),
            ));
        }

        let mut options = typed("header");
        let mut text = text_object(text, false, true, false);
        text.remove(&"emoji".into());
        options.insert("text", Value::Array(text));
        Ok(Self { options })
    }

    /// `id($id)`.
    ///
    /// # Errors
    ///
    /// `LengthException` when the id is longer than 255 characters.
    pub fn id(&mut self, id: &str) -> Result<&mut Self> {
        if id.chars().count() > ID_LIMIT {
            return Err(Error::new(
                Class::Length,
                format!("Maximum length for the block id is {ID_LIMIT} characters."),
            ));
        }

        self.options.insert("block_id", Value::from(id));
        Ok(self)
    }
}

options_to_array!(SlackHeaderBlock, SlackBlockInterface);
