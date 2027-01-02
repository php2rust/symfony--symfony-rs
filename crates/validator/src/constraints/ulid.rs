//! Port of Symfony\Component\Validator\Constraints\Ulid.php and
//! UlidValidator.php: a ULID in base 32, base 58 or RFC 4122 form.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Ulid.php Constraints/UlidValidator.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::regex::preg_match;
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};

/// The named arguments of `new Ulid(...)`.
#[derive(Debug, Clone, Default)]
pub struct UlidOptions {
    pub message: Option<String>,
    pub common: Common,
    pub format: Option<String>,
}

/// `Ulid`.
#[derive(Debug, Clone, PartialEq)]
pub struct Ulid {
    pub base: ConstraintBase,
    pub message: String,
    pub format: String,
}

impl Ulid {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Ulid";
    pub const TOO_SHORT_ERROR: &'static str = "7b44804e-37d5-4df4-9bdd-b738d4a45bb4";
    pub const TOO_LONG_ERROR: &'static str = "9608249f-6da1-4d53-889e-9864b58c4d37";
    pub const TOO_LARGE_ERROR: &'static str = "df8cfb9a-ce6d-4a69-ae5a-eea7ab6f278b";
    pub const INVALID_CHARACTERS_ERROR: &'static str = "e4155739-5135-4258-9c81-ae7b44b5311e";
    pub const INVALID_FORMAT_ERROR: &'static str = "34d5cdd7-5aac-4ba0-b9a2-b45e0bab3e2e";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::TOO_SHORT_ERROR, "TOO_SHORT_ERROR"),
        (Self::TOO_LONG_ERROR, "TOO_LONG_ERROR"),
        (Self::TOO_LARGE_ERROR, "TOO_LARGE_ERROR"),
        (Self::INVALID_CHARACTERS_ERROR, "INVALID_CHARACTERS_ERROR"),
        (Self::INVALID_FORMAT_ERROR, "INVALID_FORMAT_ERROR"),
    ];

    pub const FORMAT_BASE_32: &'static str = "base32";
    pub const FORMAT_BASE_58: &'static str = "base58";
    pub const FORMAT_RFC_4122: &'static str = "rfc4122";

    /// `new Ulid(...)`.
    pub fn new(options: UlidOptions) -> Result<Self, Error> {
        let format = options
            .format
            .clone()
            .unwrap_or_else(|| Self::FORMAT_BASE_32.to_owned());
        if ![
            Self::FORMAT_BASE_32,
            Self::FORMAT_BASE_58,
            Self::FORMAT_RFC_4122,
        ]
        .contains(&format.as_str())
        {
            return Err(Error::new(
                Class::ConstraintDefinition,
                format!(
                    "The \"{}\" validation format is not supported.",
                    options.format.unwrap_or_default()
                ),
            ));
        }
        Ok(Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            message: options
                .message
                .unwrap_or_else(|| "This is not a valid ULID.".to_owned()),
            format,
        })
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("format", Value::from(self.format.as_str()));
        properties
    }
}

impl ClassName for Ulid {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Ulid {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `UlidValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct UlidValidator;

impl UlidValidator {
    /// The error code of a ULID, or `None`.
    fn check(value: &[u8], format: &str) -> Result<Option<&'static str>, Error> {
        let (required_length, required_charset): (usize, &[u8]) = match format {
            Ulid::FORMAT_BASE_58 => (
                22,
                b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz",
            ),
            Ulid::FORMAT_RFC_4122 => (36, b"0123456789ABCDEFabcdef-"),
            _ => (
                26,
                b"0123456789ABCDEFGHJKMNPQRSTVWXYZabcdefghjkmnpqrstvwxyz",
            ),
        };

        if value.len() != required_length {
            return Ok(Some(if required_length > value.len() {
                Ulid::TOO_SHORT_ERROR
            } else {
                Ulid::TOO_LONG_ERROR
            }));
        }

        // strlen($value) !== strspn($value, $requiredCharset)
        if !value.iter().all(|byte| required_charset.contains(byte)) {
            return Ok(Some(Ulid::INVALID_CHARACTERS_ERROR));
        }

        let too_large = match format {
            // Largest valid ULID is '7ZZZZZZZZZZZZZZZZZZZZZZZZZ'
            // Cf https://github.com/ulid/spec#overflow-errors-when-parsing-base32-strings
            Ulid::FORMAT_BASE_32 => value[0] > b'7',
            // The Base58 alphabet is in ASCII order, so equal-length values
            // can be compared as strings.
            Ulid::FORMAT_BASE_58 => value > b"YcVfxkQb6JRzqk5kF2tNLv".as_slice(),
            _ => false,
        };
        if too_large {
            return Ok(Some(Ulid::TOO_LARGE_ERROR));
        }

        if format == Ulid::FORMAT_RFC_4122
            && preg_match("/^[^-]{8}-[^-]{4}-[^-]{4}-[^-]{4}-[^-]{12}$/", value)? != Some(true)
        {
            return Ok(Some(Ulid::INVALID_FORMAT_ERROR));
        }
        Ok(None)
    }
}

impl ConstraintValidatorInterface for UlidValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Ulid>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !value.is_scalar_or_stringable() {
            return Err(Error::unexpected_value(value, "string"));
        }

        let value = value
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));

        if let Some(code) = Self::check(value.as_bytes(), &constraint.format)? {
            let mut parameters = PhpArray::new();
            parameters.insert(
                "{{ value }}",
                Value::from(format_value(&Value::String(value.clone()), Format::NONE)),
            );
            parameters.insert("{{ format }}", Value::from(constraint.format.as_str()));
            context
                .build_violation(constraint.message.as_str())?
                .set_parameters(parameters)
                .set_code(code)
                .add_violation()?;
        }
        Ok(())
    }
}
