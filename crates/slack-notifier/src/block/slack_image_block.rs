//! Port of Symfony\Component\Notifier\Bridge\Slack\Block\SlackImageBlock.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/slack-notifier Block/SlackImageBlock.php

use php2rs_compatibility_tools::value::PhpArray;

use super::{SlackBlockInterface, image_object, options_to_array};

/// `final class SlackImageBlock extends AbstractSlackBlock`.
#[derive(Debug, Clone)]
pub struct SlackImageBlock {
    options: PhpArray,
}

impl SlackImageBlock {
    /// `new SlackImageBlock($url, $text)`.
    #[must_use]
    pub fn new(url: &str, text: &str) -> Self {
        Self {
            options: image_object(url, text),
        }
    }
}

options_to_array!(SlackImageBlock, SlackBlockInterface);
