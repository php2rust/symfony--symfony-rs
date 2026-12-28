//! Port of Symfony\Component\Validator\Constraints\Issn.php and
//! IssnValidator.php: an International Standard Serial Number.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Issn.php Constraints/IssnValidator.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

/// The named arguments of `new Issn(...)`.
#[derive(Debug, Clone, Default)]
pub struct IssnOptions {
    pub message: Option<String>,
    pub case_sensitive: Option<bool>,
    pub require_hyphen: Option<bool>,
    pub common: Common,
}

/// `Issn`.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the constraint's public options, as upstream has them"
)]
pub struct Issn {
    pub base: ConstraintBase,
    pub message: String,
    pub case_sensitive: bool,
    pub require_hyphen: bool,
}

impl Issn {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Issn";
    pub const TOO_SHORT_ERROR: &'static str = "6a20dd3d-f463-4460-8e7b-18a1b98abbfb";
    pub const TOO_LONG_ERROR: &'static str = "37cef893-5871-464e-8b12-7fb79324833c";
    pub const MISSING_HYPHEN_ERROR: &'static str = "2983286f-8134-4693-957a-1ec4ef887b15";
    pub const INVALID_CHARACTERS_ERROR: &'static str = "a663d266-37c2-4ece-a914-ae891940c588";
    pub const INVALID_CASE_ERROR: &'static str = "7b6dd393-7523-4a6c-b84d-72b91bba5e1a";
    pub const CHECKSUM_FAILED_ERROR: &'static str = "b0f92dbc-667c-48de-b526-ad9586d43e85";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::TOO_SHORT_ERROR, "TOO_SHORT_ERROR"),
        (Self::TOO_LONG_ERROR, "TOO_LONG_ERROR"),
        (Self::MISSING_HYPHEN_ERROR, "MISSING_HYPHEN_ERROR"),
        (Self::INVALID_CHARACTERS_ERROR, "INVALID_CHARACTERS_ERROR"),
        (Self::INVALID_CASE_ERROR, "INVALID_CASE_ERROR"),
        (Self::CHECKSUM_FAILED_ERROR, "CHECKSUM_FAILED_ERROR"),
    ];

    /// `new Issn(...)`.
    pub fn new(options: IssnOptions) -> Self {
        Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            message: options
                .message
                .unwrap_or_else(|| "This value is not a valid ISSN.".to_owned()),
            case_sensitive: options.case_sensitive.unwrap_or(false),
            require_hyphen: options.require_hyphen.unwrap_or(false),
        }
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("caseSensitive", Value::Bool(self.case_sensitive));
        properties.insert("requireHyphen", Value::Bool(self.require_hyphen));
        properties
    }
}

impl ClassName for Issn {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Issn {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `IssnValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct IssnValidator;

impl IssnValidator {
    /// The error code of an ISSN, or `None` when it is valid.
    fn check(value: &[u8], constraint: &Issn) -> Option<&'static str> {
        let mut canonical = value.to_vec();

        // 1234-567X
        //     ^
        if canonical.get(4) == Some(&b'-') {
            // remove hyphen
            canonical.remove(4);
        } else if constraint.require_hyphen {
            return Some(Issn::MISSING_HYPHEN_ERROR);
        }

        if canonical.len() < 8 {
            return Some(Issn::TOO_SHORT_ERROR);
        }
        if canonical.len() > 8 {
            return Some(Issn::TOO_LONG_ERROR);
        }

        // 1234567X
        // ^^^^^^^ digits only
        if !canonical[..7].iter().all(u8::is_ascii_digit) {
            return Some(Issn::INVALID_CHARACTERS_ERROR);
        }

        // 1234567X
        //        ^ digit, x or X
        let last = canonical[7];
        if !last.is_ascii_digit() && last != b'x' && last != b'X' {
            return Some(Issn::INVALID_CHARACTERS_ERROR);
        }

        // 1234567X
        //        ^ case-sensitive?
        if constraint.case_sensitive && last == b'x' {
            return Some(Issn::INVALID_CASE_ERROR);
        }

        // Calculate a checksum. "X" equals 10.
        let mut check_sum = if last == b'X' || last == b'x' {
            10
        } else {
            u32::from(last - b'0')
        };
        for (i, &digit) in (0_u32..).zip(&canonical[..7]) {
            // Multiply the first digit by 8, the second by 7, etc.
            check_sum += (8 - i) * u32::from(digit - b'0');
        }

        (check_sum % 11 != 0).then_some(Issn::CHECKSUM_FAILED_ERROR)
    }
}

impl ConstraintValidatorInterface for IssnValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Issn>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !value.is_scalar_or_stringable() {
            return Err(Error::unexpected_value(value, "string"));
        }

        let value = value
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));

        if let Some(code) = Self::check(value.as_bytes(), constraint) {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter(
                    "{{ value }}",
                    format_value(&Value::String(value.clone()), Format::NONE),
                )
                .set_code(code)
                .add_violation()?;
        }
        Ok(())
    }
}
