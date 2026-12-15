//! Port of Symfony\Component\Translation\Formatter\MessageFormatter.php,
//! MessageFormatterInterface.php and IntlFormatterInterface.php.
//!
//! `IntlFormatter` (ICU `MessageFormat`) is not ported: without an intl
//! formatter given, `formatIntl()` throws the `LogicException` upstream's
//! `IntlFormatter` throws when PHP has no `\MessageFormatter`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Formatter/MessageFormatter.php Formatter/MessageFormatterInterface.php Formatter/IntlFormatterInterface.php

#[expect(
    clippy::disallowed_types,
    reason = "the translator and intl formatter are PHP objects shared by handle"
)]
use std::rc::Rc;

use php_value::{PhpArray, PhpString, Thrown};
use symfony_translation_contracts::TranslatorInterface;

use crate::identity_translator::IdentityTranslator;

/// `MessageFormatterInterface`.
pub trait MessageFormatterInterface {
    /// `format($message, $locale, $parameters)`.
    fn format(
        &self,
        message: &[u8],
        locale: &[u8],
        parameters: &PhpArray,
    ) -> Result<PhpString, Thrown>;

    /// `$this instanceof IntlFormatterInterface`.
    fn as_intl(&self) -> Option<&dyn IntlFormatterInterface> {
        None
    }
}

/// `IntlFormatterInterface`.
pub trait IntlFormatterInterface {
    /// `formatIntl($message, $locale, $parameters)`.
    fn format_intl(
        &self,
        message: &[u8],
        locale: &[u8],
        parameters: &PhpArray,
    ) -> Result<PhpString, Thrown>;
}

/// `MessageFormatter`.
#[expect(
    clippy::disallowed_types,
    reason = "the translator and intl formatter are PHP objects shared by handle"
)]
pub struct MessageFormatter {
    translator: Rc<dyn TranslatorInterface>,
    intl_formatter: Option<Rc<dyn IntlFormatterInterface>>,
}

impl std::fmt::Debug for MessageFormatter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MessageFormatter")
    }
}

impl Default for MessageFormatter {
    fn default() -> Self {
        Self::new(None, None)
    }
}

impl MessageFormatter {
    /// `new MessageFormatter($translator, $intlFormatter)`: the translator
    /// is an identity translator used as selector for pluralization.
    #[expect(
        clippy::disallowed_types,
        reason = "the translator and intl formatter are PHP objects shared by handle"
    )]
    pub fn new(
        translator: Option<Rc<dyn TranslatorInterface>>,
        intl_formatter: Option<Rc<dyn IntlFormatterInterface>>,
    ) -> Self {
        Self {
            translator: translator.unwrap_or_else(|| Rc::new(IdentityTranslator::new())),
            intl_formatter,
        }
    }
}

impl MessageFormatterInterface for MessageFormatter {
    fn format(
        &self,
        message: &[u8],
        locale: &[u8],
        parameters: &PhpArray,
    ) -> Result<PhpString, Thrown> {
        self.translator
            .trans(Some(message), parameters, None, Some(locale))
    }

    fn as_intl(&self) -> Option<&dyn IntlFormatterInterface> {
        Some(self)
    }
}

impl IntlFormatterInterface for MessageFormatter {
    fn format_intl(
        &self,
        message: &[u8],
        locale: &[u8],
        parameters: &PhpArray,
    ) -> Result<PhpString, Thrown> {
        match &self.intl_formatter {
            Some(intl_formatter) => intl_formatter.format_intl(message, locale, parameters),
            None => Err(Thrown::new(
                "Symfony\\Component\\Translation\\Exception\\LogicException",
                "Cannot parse message translation: please install the \"intl\" PHP extension or the \"symfony/polyfill-intl-messageformatter\" package.",
                0,
            )),
        }
    }
}
