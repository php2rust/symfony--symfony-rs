//! Port of Symfony\Component\Validator\Constraints\Uuid.php and
//! UuidValidator.php: a UUID, in the strict RFC 4122 form or in loose
//! forms that some other systems allow.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Uuid.php Constraints/UuidValidator.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{ClassName, Common, Normalizer, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

/// The named arguments of `new Uuid(...)`. `versions` is `array|int`:
/// one version is a list of one.
#[derive(Debug, Clone, Default)]
pub struct UuidOptions {
    pub message: Option<String>,
    pub versions: Option<Vec<i64>>,
    pub strict: Option<bool>,
    pub normalizer: Option<Normalizer>,
    pub common: Common,
}

/// `Uuid`.
#[derive(Debug, Clone, PartialEq)]
pub struct Uuid {
    pub base: ConstraintBase,
    pub message: String,
    pub strict: bool,
    pub versions: Vec<i64>,
    pub normalizer: Option<Normalizer>,
}

impl Uuid {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Uuid";
    pub const TOO_SHORT_ERROR: &'static str = "aa314679-dac9-4f54-bf97-b2049df8f2a3";
    pub const TOO_LONG_ERROR: &'static str = "494897dd-36f8-4d31-8923-71a8d5f3000d";
    pub const INVALID_CHARACTERS_ERROR: &'static str = "51120b12-a2bc-41bf-aa53-cd73daf330d0";
    pub const INVALID_HYPHEN_PLACEMENT_ERROR: &'static str = "98469c83-0309-4f5d-bf95-a496dcaa869c";
    pub const INVALID_VERSION_ERROR: &'static str = "21ba13b4-b185-4882-ac6f-d147355987eb";
    pub const INVALID_TIME_BASED_VERSION_ERROR: &'static str =
        "484081ca-6fbd-11ed-ade8-a3bdfd0fcf2f";
    pub const INVALID_VARIANT_ERROR: &'static str = "164ef693-2b9d-46de-ad7f-836201f0c2db";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::TOO_SHORT_ERROR, "TOO_SHORT_ERROR"),
        (Self::TOO_LONG_ERROR, "TOO_LONG_ERROR"),
        (Self::INVALID_CHARACTERS_ERROR, "INVALID_CHARACTERS_ERROR"),
        (
            Self::INVALID_HYPHEN_PLACEMENT_ERROR,
            "INVALID_HYPHEN_PLACEMENT_ERROR",
        ),
        (Self::INVALID_VERSION_ERROR, "INVALID_VERSION_ERROR"),
        (Self::INVALID_VARIANT_ERROR, "INVALID_VARIANT_ERROR"),
        (
            Self::INVALID_TIME_BASED_VERSION_ERROR,
            "INVALID_TIME_BASED_VERSION_ERROR",
        ),
    ];

    pub const V1_MAC: i64 = 1;
    pub const V2_DCE: i64 = 2;
    pub const V3_MD5: i64 = 3;
    pub const V4_RANDOM: i64 = 4;
    pub const V5_SHA1: i64 = 5;
    pub const V6_SORTABLE: i64 = 6;
    pub const V7_MONOTONIC: i64 = 7;
    pub const V8_CUSTOM: i64 = 8;

    pub const ALL_VERSIONS: [i64; 8] = [
        Self::V1_MAC,
        Self::V2_DCE,
        Self::V3_MD5,
        Self::V4_RANDOM,
        Self::V5_SHA1,
        Self::V6_SORTABLE,
        Self::V7_MONOTONIC,
        Self::V8_CUSTOM,
    ];

    pub const TIME_BASED_VERSIONS: [i64; 3] = [Self::V1_MAC, Self::V6_SORTABLE, Self::V7_MONOTONIC];

    /// `new Uuid(...)`. A normalizer is a callable by its type here, so
    /// upstream's "must be a valid callable" check cannot fail.
    pub fn new(options: UuidOptions) -> Self {
        Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            message: options
                .message
                .unwrap_or_else(|| "This is not a valid UUID.".to_owned()),
            strict: options.strict.unwrap_or(true),
            versions: options
                .versions
                .unwrap_or_else(|| Self::ALL_VERSIONS.to_vec()),
            normalizer: options.normalizer,
        }
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("strict", Value::Bool(self.strict));
        properties.insert(
            "versions",
            Value::Array(
                (0_i64..)
                    .zip(self.versions.iter().copied().map(Value::Int))
                    .collect(),
            ),
        );
        properties.insert(
            "normalizer",
            self.normalizer
                .as_ref()
                .and_then(Normalizer::name)
                .map_or(Value::Null, Value::from),
        );
        properties
    }
}

impl ClassName for Uuid {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Uuid {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `UuidValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct UuidValidator;

impl UuidValidator {
    pub const STRICT_LENGTH: usize = 36;
    pub const STRICT_FIRST_HYPHEN_POSITION: usize = 8;
    pub const STRICT_LAST_HYPHEN_POSITION: usize = 23;
    pub const STRICT_VERSION_POSITION: usize = 14;
    pub const STRICT_VARIANT_POSITION: usize = 19;
    pub const LOOSE_MAX_LENGTH: usize = 39;
    pub const LOOSE_FIRST_HYPHEN_POSITION: usize = 4;

    /// `validateLoose()`: the error code, or `None`.
    fn validate_loose(value: &[u8]) -> Option<&'static str> {
        let trimmed = trim_brackets(value);
        let mut h = Self::LOOSE_FIRST_HYPHEN_POSITION;
        let mut l = Self::LOOSE_MAX_LENGTH;
        let mut i = 0;
        while i < l {
            let Some(&char) = trimmed.get(i) else {
                return Some(Uuid::TOO_SHORT_ERROR);
            };
            if char == b'-' {
                if i != h {
                    return Some(Uuid::INVALID_HYPHEN_PLACEMENT_ERROR);
                }
                h += 5;
                i += 1;
                continue;
            }
            if i == h {
                h += 4;
                l -= 1;
            }
            if !char.is_ascii_hexdigit() {
                return Some(Uuid::INVALID_CHARACTERS_ERROR);
            }
            i += 1;
        }
        (trimmed.len() > i).then_some(Uuid::TOO_LONG_ERROR)
    }

    /// `validateStrict()`: the error codes, in the order upstream adds
    /// them (a too long UUID can also have a bad version and variant).
    fn validate_strict(value: &[u8], constraint: &Uuid) -> Vec<&'static str> {
        let mut h = Self::STRICT_FIRST_HYPHEN_POSITION;
        for i in 0..Self::STRICT_LENGTH {
            let Some(&char) = value.get(i) else {
                return vec![Uuid::TOO_SHORT_ERROR];
            };
            if char == b'-' {
                if i != h {
                    return vec![Uuid::INVALID_HYPHEN_PLACEMENT_ERROR];
                }
                if h < Self::STRICT_LAST_HYPHEN_POSITION {
                    h += 5;
                }
                continue;
            }
            if !char.is_ascii_hexdigit() {
                return vec![Uuid::INVALID_CHARACTERS_ERROR];
            }
            if i == h {
                return vec![Uuid::INVALID_HYPHEN_PLACEMENT_ERROR];
            }
        }

        let mut codes = Vec::new();
        if value.len() > Self::STRICT_LENGTH {
            codes.push(Uuid::TOO_LONG_ERROR);
        }

        // in_array() compares the version character loosely with the
        // integer versions: only a digit can be equal to one
        let version = value[Self::STRICT_VERSION_POSITION];
        let has_version =
            version.is_ascii_digit() && constraint.versions.contains(&i64::from(version - b'0'));
        if !has_version {
            codes.push(if constraint.versions == Uuid::TIME_BASED_VERSIONS {
                Uuid::INVALID_TIME_BASED_VERSION_ERROR
            } else {
                Uuid::INVALID_VERSION_ERROR
            });
        }

        let variant = char::from(value[Self::STRICT_VARIANT_POSITION])
            .to_digit(16)
            .unwrap_or(0);
        if variant & 0b1100 != 0b1000 {
            codes.push(Uuid::INVALID_VARIANT_ERROR);
        }
        codes
    }
}

impl ConstraintValidatorInterface for UuidValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Uuid>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !value.is_scalar_or_stringable() {
            return Err(Error::unexpected_value(value, "string"));
        }

        let mut value = value
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));

        if let Some(normalizer) = &constraint.normalizer {
            value = normalizer.call(&value)?.to_php_string().unwrap_or_default();
        }

        let codes = if constraint.strict {
            Self::validate_strict(value.as_bytes(), constraint)
        } else {
            Self::validate_loose(value.as_bytes()).into_iter().collect()
        };

        for code in codes {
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

/// `trim($value, '[]{}')`.
fn trim_brackets(value: &[u8]) -> &[u8] {
    let strip = |byte: &u8| matches!(byte, b'[' | b']' | b'{' | b'}');
    let start = value
        .iter()
        .position(|byte| !strip(byte))
        .unwrap_or(value.len());
    let end = value
        .iter()
        .rposition(|byte| !strip(byte))
        .map_or(start, |i| i + 1);
    &value[start..end]
}
