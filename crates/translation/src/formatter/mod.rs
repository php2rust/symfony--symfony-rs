//! Port of Symfony\Component\Translation\Formatter: `MessageFormatter`
//! (parameters and plural forms through a translator, `IdentityTranslator`
//! by default) and the ICU formatter's interface.
//!
//! `IntlFormatter` formats with PHP's `\MessageFormatter` (ICU's
//! `MessageFormat`) from php2rust-intl-format; a message it does not
//! format (number and date skeletons, `spellout`) throws a
//! `LogicException` that says so (README.md).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Formatter/MessageFormatter.php Formatter/MessageFormatterInterface.php Formatter/IntlFormatterInterface.php Formatter/IntlFormatter.php

use std::sync::Arc;

use php2rs_compatibility_tools::intl_format::{
    MessageError, MessageFormatter as IcuMessageFormatter,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown};
use symfony_translation_contracts::TranslatorInterface;

use crate::exception::Class;
use crate::identity_translator::IdentityTranslator;

/// `class_exists(\MessageFormatter::class)`: PHP's intl `MessageFormatter`
/// (php2rust-intl-format).
pub const MESSAGE_FORMATTER_EXISTS: bool = true;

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

/// `IntlFormatter`. Upstream keeps the formatters it made by locale and
/// message; this one makes one per call, which answers the same.
#[derive(Clone, Copy, Debug, Default)]
pub struct IntlFormatter;

impl IntlFormatterInterface for IntlFormatter {
    fn format_intl(
        &self,
        message: &[u8],
        locale: &str,
        parameters: &PhpArray,
    ) -> Result<PhpString, Thrown> {
        // MessageFormatter constructor throws an exception if the message is empty
        if message.is_empty() {
            return Ok(PhpString::from(&b""[..]));
        }
        // without argument, MessageFormatter returns the message as is, unless a quote is doubled or precedes "}"
        let contains = |pair: &[u8]| message.windows(2).any(|w| w == pair);
        if !message.contains(&b'{') && !contains(b"''") && !contains(b"'}") {
            return Ok(PhpString::from(message));
        }
        let unsupported = |what: &dyn std::fmt::Display| {
            Thrown::new(
                Class::Logic.name(),
                format!("Not supported by this port: {what}"),
                0,
            )
        };
        let pattern =
            str::from_utf8(message).map_err(|_| unsupported(&"a message that is not UTF-8"))?;
        let formatter = match IcuMessageFormatter::new(Some(locale), pattern) {
            Ok(formatter) => formatter,
            Err(MessageError::Intl { code, message }) => {
                return Err(Thrown::new(
                    Class::InvalidArgument.name(),
                    format!("Invalid message format (error #{code}): {message}"),
                    0,
                ));
            }
            Err(e) => return Err(unsupported(&e)),
        };
        let mut arguments = parameters.clone();
        for (key, value) in parameters.iter() {
            if let Key::Str(name) = key
                && matches!(name.as_bytes().first(), Some(b'%' | b'{'))
            {
                arguments.remove(key);
                let trimmed = trim_chars(name.as_bytes(), b"%{ }");
                arguments.insert(PhpString::from(trimmed), value.clone());
            }
        }
        match formatter.format(&arguments) {
            Ok(Some(text)) => Ok(PhpString::from(text)),
            Ok(None) => Err(Thrown::new(
                Class::InvalidArgument.name(),
                format!(
                    "Unable to format message (error #{}): {}",
                    formatter.get_error_code(),
                    formatter.get_error_message()
                ),
                0,
            )),
            Err(MessageError::Error(message)) => Err(Thrown::new("Error", message, 0)),
            Err(e) => Err(unsupported(&e)),
        }
    }
}

/// `trim($s, $characters)`.
fn trim_chars<'a>(s: &'a [u8], characters: &[u8]) -> &'a [u8] {
    let start = s
        .iter()
        .position(|b| !characters.contains(b))
        .unwrap_or(s.len());
    let end = s
        .iter()
        .rposition(|b| !characters.contains(b))
        .map_or(start, |i| i + 1);
    &s[start..end.max(start)]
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
