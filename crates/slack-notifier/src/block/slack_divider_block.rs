//! Port of Symfony\Component\Notifier\Bridge\Slack\Block\SlackDividerBlock.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/slack-notifier Block/SlackDividerBlock.php

use php2rs_compatibility_tools::value::PhpArray;

use super::{SlackBlockInterface, options_to_array, typed};

/// `final class SlackDividerBlock extends AbstractSlackBlock`.
#[derive(Debug, Clone)]
pub struct SlackDividerBlock {
    options: PhpArray,
}

impl SlackDividerBlock {
    /// `new SlackDividerBlock()`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            options: typed("divider"),
        }
    }
}

impl Default for SlackDividerBlock {
    fn default() -> Self {
        Self::new()
    }
}

options_to_array!(SlackDividerBlock, SlackBlockInterface);
