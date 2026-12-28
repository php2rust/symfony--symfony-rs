//! Port of Symfony\Component\Validator\Constraints\Email.php and
//! EmailValidator.php: the value is an email address, by the HTML5
//! pattern (with or without a top-level domain) or, in `strict` mode, by
//! egulias/email-validator.
//!
//! The strict mode uses the port of egulias/email-validator (feature
//! `email-strict`; upstream only suggests the package); without it a
//! `strict` mode validation is an error, never an answer.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Email.php Constraints/EmailValidator.php

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{ClassName, Common, Normalizer, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};

/// The named arguments of `new Email(...)`.
#[derive(Debug, Clone, Default)]
pub struct EmailOptions {
    pub message: Option<String>,
    pub mode: Option<String>,
    pub normalizer: Option<Normalizer>,
    pub common: Common,
}

/// `Email`.
#[derive(Debug, Clone, PartialEq)]
pub struct Email {
    pub base: ConstraintBase,
    pub message: String,
    pub mode: Option<String>,
    pub normalizer: Option<Normalizer>,
}

impl Email {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Email";
    pub const VALIDATION_MODE_HTML5_ALLOW_NO_TLD: &'static str = "html5-allow-no-tld";
    pub const VALIDATION_MODE_HTML5: &'static str = "html5";
    pub const VALIDATION_MODE_STRICT: &'static str = "strict";
    pub const INVALID_FORMAT_ERROR: &'static str = "bd79c0ab-ddba-46cc-a703-a7a4b08de310";
    pub const VALIDATION_MODES: [&'static str; 3] = [
        Self::VALIDATION_MODE_HTML5_ALLOW_NO_TLD,
        Self::VALIDATION_MODE_HTML5,
        Self::VALIDATION_MODE_STRICT,
    ];
    const ERROR_NAMES: &'static [(&'static str, &'static str)] =
        &[(Self::INVALID_FORMAT_ERROR, "INVALID_FORMAT_ERROR")];

    /// `new Email(...)` with named arguments (the `$options` array is no
    /// longer supported upstream). A normalizer is a callable by its type
    /// here, so upstream's "must be a valid callable" check cannot fail.
    pub fn new(options: EmailOptions) -> Result<Self, Error> {
        if let Some(mode) = &options.mode
            && !Self::VALIDATION_MODES.contains(&mode.as_str())
        {
            return Err(Error::new(
                Class::InvalidArgument,
                "The \"mode\" parameter value is not valid.",
            ));
        }
        Ok(Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            message: options
                .message
                .unwrap_or_else(|| "This value is not a valid email address.".to_owned()),
            mode: options.mode,
            normalizer: options.normalizer,
        })
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert(
            "mode",
            self.mode.as_deref().map_or(Value::Null, Value::from),
        );
        properties.insert("normalizer", Normalizer::to_value(self.normalizer.as_ref()));
        properties
    }
}

impl ClassName for Email {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Email {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

const PATTERN_HTML5_ALLOW_NO_TLD: &str = "/^[a-zA-Z0-9.!#$%&'*+\\/=?^_`{|}~-]+@[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?(?:\\.[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?)*$/D";
const PATTERN_HTML5: &str = "/^[a-zA-Z0-9.!#$%&'*+\\/=?^_`{|}~-]+@[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?(?:\\.[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?)+$/D";

/// `EmailValidator`.
#[derive(Debug, Clone)]
pub struct EmailValidator {
    default_mode: String,
}

impl Default for EmailValidator {
    /// `new EmailValidator()`: HTML5 mode by default.
    fn default() -> Self {
        Self {
            default_mode: Email::VALIDATION_MODE_HTML5.to_owned(),
        }
    }
}

impl EmailValidator {
    /// `new EmailValidator($defaultMode)`.
    pub fn new(default_mode: &str) -> Result<Self, Error> {
        if !Email::VALIDATION_MODES.contains(&default_mode) {
            return Err(Error::new(
                Class::InvalidArgument,
                "The \"defaultMode\" parameter value is not valid.",
            ));
        }
        Ok(Self {
            default_mode: default_mode.to_owned(),
        })
    }
}

/// `(new EguliasEmailValidator())->isValid($value, new
/// NoRFCWarningsValidation())`.
#[cfg(feature = "email-strict")]
#[expect(
    clippy::unnecessary_wraps,
    reason = "the same signature as without the feature"
)]
fn strict_is_valid(value: &[u8]) -> Result<bool, Error> {
    use email_validator::EmailValidator as EguliasEmailValidator;
    use email_validator::validation::NoRfcWarningsValidation;

    let mut strict_validator = EguliasEmailValidator::new();
    Ok(strict_validator.is_valid(value, &mut NoRfcWarningsValidation::new()))
}

/// Without egulias/email-validator: an error.
#[cfg(not(feature = "email-strict"))]
fn strict_is_valid(_value: &[u8]) -> Result<bool, Error> {
    Err(Error::php(Thrown::new(
        "Unsupported",
        "Email: the strict mode needs egulias/email-validator (feature email-strict)",
        0,
    )))
}

/// `preg_match($pattern, $value)` of one of the HTML5 patterns, which
/// php-pcre compiles.
fn matches(pattern: &str, value: &[u8]) -> Result<bool, Error> {
    let pcre = Pcre::new(pattern.as_bytes())
        .map_err(|error| Error::php(Thrown::new("Unsupported", error.to_string(), 0)))?;
    Ok(pcre.is_match(value).unwrap_or(false))
}

impl ConstraintValidatorInterface for EmailValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Email>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !value.is_scalar_or_stringable() {
            return Err(Error::unexpected_value(value, "string"));
        }

        let mut string = value
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));
        if string.is_empty() {
            return Ok(());
        }

        if let Some(normalizer) = &constraint.normalizer {
            string = normalizer
                .call(&string)?
                .to_php_string()
                .unwrap_or_default();
        }

        // `$constraint->mode = $this->defaultMode` when it has none.
        let mode = constraint.mode.as_deref().unwrap_or(&self.default_mode);

        let valid = match mode {
            Email::VALIDATION_MODE_HTML5 => matches(PATTERN_HTML5, string.as_bytes())?,
            Email::VALIDATION_MODE_HTML5_ALLOW_NO_TLD => {
                matches(PATTERN_HTML5_ALLOW_NO_TLD, string.as_bytes())?
            }
            Email::VALIDATION_MODE_STRICT => strict_is_valid(string.as_bytes())?,
            _ => {
                return Err(Error::new(
                    Class::InvalidArgument,
                    format!(
                        "The \"{}::$mode\" parameter value is not valid.",
                        Email::CLASS
                    ),
                ));
            }
        };

        if !valid {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter(
                    "{{ value }}",
                    format_value(&Value::String(string), Format::NONE),
                )
                .set_code(Email::INVALID_FORMAT_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}
