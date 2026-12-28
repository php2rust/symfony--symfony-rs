//! Port of Symfony\Component\Notifier\Bridge\Slack\Block\SlackImageBlockElement.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/slack-notifier Block/SlackImageBlockElement.php

use php2rs_compatibility_tools::value::PhpArray;

use super::{SlackBlockElementInterface, image_object, options_to_array};

/// `final class SlackImageBlockElement extends AbstractSlackBlockElement`.
#[derive(Debug, Clone)]
pub struct SlackImageBlockElement {
    options: PhpArray,
}

impl SlackImageBlockElement {
    /// `new SlackImageBlockElement($url, $text)`.
    #[must_use]
    pub fn new(url: &str, text: &str) -> Self {
        Self {
            options: image_object(url, text),
        }
    }
}

options_to_array!(SlackImageBlockElement, SlackBlockElementInterface);
