//! Port of Symfony\Component\Validator\Constraints\Isbn.php and
//! IsbnValidator.php: an ISBN-10 and/or ISBN-13 number.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Isbn.php Constraints/IsbnValidator.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

/// The named arguments of `new Isbn(...)`.
#[derive(Debug, Clone, Default)]
pub struct IsbnOptions {
    pub r#type: Option<String>,
    pub message: Option<String>,
    pub isbn10_message: Option<String>,
    pub isbn13_message: Option<String>,
    pub both_isbn_message: Option<String>,
    pub common: Common,
}

/// `Isbn`.
#[derive(Debug, Clone, PartialEq)]
pub struct Isbn {
    pub base: ConstraintBase,
    pub isbn10_message: String,
    pub isbn13_message: String,
    pub both_isbn_message: String,
    pub r#type: Option<String>,
    pub message: Option<String>,
}

impl Isbn {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Isbn";
    pub const ISBN_10: &'static str = "isbn10";
    pub const ISBN_13: &'static str = "isbn13";

    pub const TOO_SHORT_ERROR: &'static str = "949acbb0-8ef5-43ed-a0e9-032dfd08ae45";
    pub const TOO_LONG_ERROR: &'static str = "3171387d-f80a-47b3-bd6e-60598545316a";
    pub const INVALID_CHARACTERS_ERROR: &'static str = "23d21cea-da99-453d-98b1-a7d916fbb339";
    pub const CHECKSUM_FAILED_ERROR: &'static str = "2881c032-660f-46b6-8153-d352d9706640";
    pub const TYPE_NOT_RECOGNIZED_ERROR: &'static str = "fa54a457-f042-441f-89c4-066ee5bdd3e1";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::TOO_SHORT_ERROR, "TOO_SHORT_ERROR"),
        (Self::TOO_LONG_ERROR, "TOO_LONG_ERROR"),
        (Self::INVALID_CHARACTERS_ERROR, "INVALID_CHARACTERS_ERROR"),
        (Self::CHECKSUM_FAILED_ERROR, "CHECKSUM_FAILED_ERROR"),
        (Self::TYPE_NOT_RECOGNIZED_ERROR, "TYPE_NOT_RECOGNIZED_ERROR"),
    ];

    /// `new Isbn(...)`.
    pub fn new(options: IsbnOptions) -> Self {
        Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            isbn10_message: options
                .isbn10_message
                .unwrap_or_else(|| "This value is not a valid ISBN-10.".to_owned()),
            isbn13_message: options
                .isbn13_message
                .unwrap_or_else(|| "This value is not a valid ISBN-13.".to_owned()),
            both_isbn_message: options.both_isbn_message.unwrap_or_else(|| {
                "This value is neither a valid ISBN-10 nor a valid ISBN-13.".to_owned()
            }),
            r#type: options.r#type,
            message: options.message,
        }
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("isbn10Message", Value::from(self.isbn10_message.as_str()));
        properties.insert("isbn13Message", Value::from(self.isbn13_message.as_str()));
        properties.insert(
            "bothIsbnMessage",
            Value::from(self.both_isbn_message.as_str()),
        );
        properties.insert(
            "type",
            self.r#type.as_deref().map_or(Value::Null, Value::from),
        );
        properties.insert(
            "message",
            self.message.as_deref().map_or(Value::Null, Value::from),
        );
        properties
    }
}

impl ClassName for Isbn {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Isbn {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `IsbnValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct IsbnValidator;

impl IsbnValidator {
    /// `validateIsbn10()`: `None` when valid, else the error code.
    ///
    /// The algorithm prefers `INVALID_CHARACTERS_ERROR` over
    /// `TOO_SHORT_ERROR`/`TOO_LONG_ERROR`, otherwise "0-45122-5244" passes,
    /// but "0-45122_5244" reports "too long". Error priority:
    /// 1. `INVALID_CHARACTERS_ERROR`
    /// 2. `TOO_SHORT_ERROR`/`TOO_LONG_ERROR`
    /// 3. `CHECKSUM_FAILED_ERROR`
    pub fn validate_isbn10(isbn: &[u8]) -> Option<&'static str> {
        let mut check_sum = 0;
        for i in 0..10 {
            // If we test the length before the loop, we get a
            // TOO_SHORT_ERROR when actually an INVALID_CHARACTERS_ERROR is
            // wanted, e.g. for "0-45122_5244" (typo)
            let Some(&char) = isbn.get(i) else {
                return Some(Isbn::TOO_SHORT_ERROR);
            };
            let digit = if char == b'X' && i == 9 {
                10
            } else if char.is_ascii_digit() {
                usize::from(char - b'0')
            } else {
                return Some(Isbn::INVALID_CHARACTERS_ERROR);
            };
            check_sum += digit * (10 - i);
        }
        if isbn.len() > 10 {
            return Some(Isbn::TOO_LONG_ERROR);
        }
        (check_sum % 11 != 0).then_some(Isbn::CHECKSUM_FAILED_ERROR)
    }

    /// `validateIsbn13()`: `None` when valid, else the error code, with
    /// the priority of [`Self::validate_isbn10`].
    pub fn validate_isbn13(isbn: &[u8]) -> Option<&'static str> {
        if isbn.is_empty() || !isbn.iter().all(u8::is_ascii_digit) {
            return Some(Isbn::INVALID_CHARACTERS_ERROR);
        }
        if isbn.len() < 13 {
            return Some(Isbn::TOO_SHORT_ERROR);
        }
        if isbn.len() > 13 {
            return Some(Isbn::TOO_LONG_ERROR);
        }
        let digit = |i: usize| u32::from(isbn[i] - b'0');
        let mut check_sum = 0;
        for i in (0..13).step_by(2) {
            check_sum += digit(i);
        }
        for i in (1..12).step_by(2) {
            check_sum += digit(i) * 3;
        }
        (check_sum % 10 != 0).then_some(Isbn::CHECKSUM_FAILED_ERROR)
    }

    /// `getMessage()`.
    fn get_message<'a>(constraint: &'a Isbn, r#type: Option<&str>) -> &'a str {
        if let Some(message) = &constraint.message {
            message
        } else if r#type == Some(Isbn::ISBN_10) {
            &constraint.isbn10_message
        } else if r#type == Some(Isbn::ISBN_13) {
            &constraint.isbn13_message
        } else {
            &constraint.both_isbn_message
        }
    }
}

impl ConstraintValidatorInterface for IsbnValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Isbn>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !value.is_scalar_or_stringable() {
            return Err(Error::unexpected_value(value, "string"));
        }

        let value = value
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));
        let canonical: Vec<u8> = value
            .as_bytes()
            .iter()
            .copied()
            .filter(|&byte| byte != b'-')
            .collect();
        let r#type = constraint.r#type.as_deref();

        let code = match r#type {
            // Explicitly validate against ISBN-10
            Some(Isbn::ISBN_10) => Self::validate_isbn10(&canonical),
            // Explicitly validate against ISBN-13
            Some(Isbn::ISBN_13) => Self::validate_isbn13(&canonical),
            // Try both ISBNs
            _ => {
                // First, try ISBN-10
                let mut code = Self::validate_isbn10(&canonical);
                // The ISBN can only be an ISBN-13 if the value was too long
                // for ISBN-10
                if code == Some(Isbn::TOO_LONG_ERROR) {
                    // Try ISBN-13 now
                    code = Self::validate_isbn13(&canonical);
                    // If too short, this means we have 11 or 12 digits
                    if code == Some(Isbn::TOO_SHORT_ERROR) {
                        code = Some(Isbn::TYPE_NOT_RECOGNIZED_ERROR);
                    }
                }
                code
            }
        };

        if let Some(code) = code {
            let message_type = r#type.filter(|&t| t == Isbn::ISBN_10 || t == Isbn::ISBN_13);
            context
                .build_violation(Self::get_message(constraint, message_type))?
                .set_parameter(
                    "{{ value }}",
                    format_value(&Value::String(value), Format::NONE),
                )
                .set_code(code)
                .add_violation()?;
        }
        Ok(())
    }
}
