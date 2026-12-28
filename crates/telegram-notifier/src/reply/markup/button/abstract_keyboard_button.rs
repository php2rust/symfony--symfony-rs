//! Port of Symfony\Component\Notifier\Bridge\Telegram\Reply\Markup\Button\AbstractKeyboardButton.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/telegram-notifier Reply/Markup/Button/AbstractKeyboardButton.php

use php2rs_compatibility_tools::value::PhpArray;

/// `abstract class AbstractKeyboardButton`.
pub trait AbstractKeyboardButton {
    /// `toArray()`.
    fn to_array(&self) -> PhpArray;
}
