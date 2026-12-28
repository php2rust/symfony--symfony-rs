//! Port of Symfony\Component\Translation\StaticMessage.php: a message that
//! is not translated.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation StaticMessage.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown};
use symfony_translation_contracts::{TranslatableInterface, TranslatorInterface};

/// `StaticMessage`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaticMessage {
    message: PhpString,
}

impl StaticMessage {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\Component\\Translation\\StaticMessage";

    /// `new StaticMessage($message)`.
    pub fn new(message: impl Into<PhpString>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// `getMessage()`.
    pub const fn get_message(&self) -> &PhpString {
        &self.message
    }
}

impl TranslatableInterface for StaticMessage {
    /// `trans($translator, $locale)`: the message as it is.
    fn trans(
        &self,
        _translator: &dyn TranslatorInterface,
        _locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        Ok(self.message.clone())
    }
}

impl PhpObject for StaticMessage {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(Self::CLASS)
            || class.eq_ignore_ascii_case("Symfony\\Contracts\\Translation\\TranslatableInterface")
    }
}
