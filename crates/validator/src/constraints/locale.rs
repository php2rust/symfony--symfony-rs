//! Port of Symfony\Component\Validator\Constraints\Locale.php and
//! LocaleValidator.php: a locale that symfony/intl's `Locales` knows,
//! after `\Locale::canonicalize()` by default.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Locale.php Constraints/LocaleValidator.php

use php2rs_compatibility_tools::intl::locale_canonicalize;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use symfony_intl::locales::Locales;

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::intl_code::intl_error;
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

/// The named arguments of `new Locale(...)`. symfony/intl is always there
/// in this port, and an options array is not a Rust argument, so `new`
/// never throws.
#[derive(Debug, Clone, Default)]
pub struct LocaleOptions {
    pub message: Option<String>,
    pub canonicalize: Option<bool>,
    pub common: Common,
}

/// `Locale`.
#[derive(Debug, Clone, PartialEq)]
pub struct Locale {
    pub base: ConstraintBase,
    pub message: String,
    pub canonicalize: bool,
}

impl Locale {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Locale";

    pub const NO_SUCH_LOCALE_ERROR: &'static str = "a0af4293-1f1a-4a1c-a328-979cba6182a2";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] =
        &[(Self::NO_SUCH_LOCALE_ERROR, "NO_SUCH_LOCALE_ERROR")];

    /// `new Locale(...)`.
    pub fn new(options: LocaleOptions) -> Self {
        Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            message: options
                .message
                .unwrap_or_else(|| "This value is not a valid locale.".to_owned()),
            canonicalize: options.canonicalize.unwrap_or(true),
        }
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("canonicalize", Value::Bool(self.canonicalize));
        properties
    }
}

impl ClassName for Locale {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Locale {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `LocaleValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct LocaleValidator;

/// `/^[a-zA-Z0-9_-]++(?:\.[a-zA-Z0-9_-]++)?(?:@[a-zA-Z0-9]++)?$/D`.
fn is_locale_id(text: &str) -> bool {
    let is_name = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    };
    let (text, modifier) = match text.split_once('@') {
        Some((text, modifier)) => (text, Some(modifier)),
        None => (text, None),
    };
    let (id, codeset) = match text.split_once('.') {
        Some((id, codeset)) => (id, Some(codeset)),
        None => (text, None),
    };
    is_name(id)
        && codeset.is_none_or(is_name)
        && modifier.is_none_or(|m| !m.is_empty() && m.bytes().all(|b| b.is_ascii_alphanumeric()))
}

impl ConstraintValidatorInterface for LocaleValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Locale>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !value.is_scalar_or_stringable() {
            return Err(Error::unexpected_value(value, "string"));
        }

        let input = value
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));

        let locale = match std::str::from_utf8(input.as_bytes()) {
            // Locale::canonicalize() drops what it cannot parse, so it only
            // gets a locale ID with an optional codeset and modifier
            Ok(text) if constraint.canonicalize && !is_locale_id(text) => None,
            Ok(text) if constraint.canonicalize => locale_canonicalize(text).map_err(|error| {
                Error::php(Thrown::new(
                    "Unsupported",
                    format!("Locale::canonicalize() of \"{}\"", error.0),
                    0,
                ))
            })?,
            Ok(text) => Some(text.to_owned()),
            // A locale with bytes that are not UTF-8 is in no data file.
            Err(_) => None,
        };

        let known = match locale {
            Some(locale) => Locales::exists(&locale).map_err(|error| intl_error(&error))?,
            None => false,
        };

        if !known {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter(
                    "{{ value }}",
                    format_value(&Value::String(input), Format::NONE),
                )
                .set_code(Locale::NO_SUCH_LOCALE_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}
