//! Port of Symfony\Component\Notifier\Bridge\Telegram\Reply\Markup\AbstractTelegramReplyMarkup.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/telegram-notifier Reply/Markup/AbstractTelegramReplyMarkup.php

use php2rs_compatibility_tools::value::PhpArray;

/// `abstract class AbstractTelegramReplyMarkup`.
pub trait AbstractTelegramReplyMarkup {
    /// `toArray()`.
    fn to_array(&self) -> PhpArray;
}
