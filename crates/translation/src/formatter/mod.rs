//! Port of Symfony\Component\Translation\Formatter: `MessageFormatter`
//! (parameters and plural forms through a translator, `IdentityTranslator`
//! by default) and the ICU formatter's interface.
//!
//! `IntlFormatter` needs PHP's `\MessageFormatter` (ICU's `MessageFormat`),
//! which this port does not have: it answers what upstream answers when
//! the class does not exist, the `LogicException` that asks to install the
//! intl extension (README.md).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Formatter/MessageFormatter.php Formatter/MessageFormatterInterface.php Formatter/IntlFormatterInterface.php Formatter/IntlFormatter.php

use std::sync::Arc;

use php_value::{PhpArray, PhpString, Thrown};
use symfony_translation_contracts::TranslatorInterface;

use crate::exception::Class;
use crate::identity_translator::IdentityTranslator;

/// `class_exists(\MessageFormatter::class)`: PHP's intl `MessageFormatter`,
/// which this port does not have yet.
pub const MESSAGE_FORMATTER_EXISTS: bool = false;

/// `MessageFormatterInterface`.
pub trait MessageFormatterInterface: Send + Sync {
    /// `format($message, $locale, $parameters)`.
    fn format(
        &self,
        message: &[u8],
        locale: &str,
        parameters: &PhpArray,
    ) -> Result<PhpString, Thrown>;

    /// The formatter as an `IntlFormatterInterface`, when it is one
    /// (`instanceof`).
    fn as_intl(&self) -> Option<&dyn IntlFormatterInterface> {
        None
    }
}

/// `IntlFormatterInterface`.
pub trait IntlFormatterInterface: Send + Sync {
    /// `formatIntl($message, $locale, $parameters)`.
    fn format_intl(
        &self,
        message: &[u8],
        locale: &str,
        parameters: &PhpArray,
    ) -> Result<PhpString, Thrown>;
}

/// `IntlFormatter`, without ICU's `MessageFormat`.
#[derive(Clone, Copy, Debug, Default)]
pub struct IntlFormatter;

impl IntlFormatterInterface for IntlFormatter {
    fn format_intl(
        &self,
        message: &[u8],
        _locale: &str,
        _parameters: &PhpArray,
    ) -> Result<PhpString, Thrown> {
        // MessageFormatter constructor throws an exception if the message is empty
        if message.is_empty() {
            return Ok(PhpString::from(&b""[..]));
        }
        Err(Thrown::new(
            Class::Logic.name(),
            "Cannot parse message translation: please install the \"intl\" PHP extension or the \"symfony/polyfill-intl-messageformatter\" package.",
            0,
        ))
    }
}

/// `MessageFormatter`.
#[derive(Clone)]
pub struct MessageFormatter {
    translator: Arc<dyn TranslatorInterface>,
    intl_formatter: Arc<dyn IntlFormatterInterface>,
}

impl std::fmt::Debug for MessageFormatter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MessageFormatter").finish_non_exhaustive()
    }
}

impl Default for MessageFormatter {
    fn default() -> Self {
        Self::new(None, None)
    }
}

impl MessageFormatter {
    /// `new MessageFormatter($translator, $intlFormatter)`.
    pub fn new(
        translator: Option<Arc<dyn TranslatorInterface>>,
        intl_formatter: Option<Arc<dyn IntlFormatterInterface>>,
    ) -> Self {
        Self {
            translator: translator.unwrap_or_else(|| Arc::new(IdentityTranslator::new())),
            intl_formatter: intl_formatter.unwrap_or_else(|| Arc::new(IntlFormatter)),
        }
    }
}

impl MessageFormatterInterface for MessageFormatter {
    fn format(
        &self,
        message: &[u8],
        locale: &str,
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
        locale: &str,
        parameters: &PhpArray,
    ) -> Result<PhpString, Thrown> {
        self.intl_formatter.format_intl(message, locale, parameters)
    }
}
