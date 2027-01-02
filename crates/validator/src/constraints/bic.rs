//! Port of Symfony\Component\Validator\Constraints\Bic.php and
//! BicValidator.php: a Business Identifier Code (ISO 9362) whose country
//! symfony/intl's `Countries` knows, optionally of the same country as an
//! IBAN given or read from a property path.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Bic.php Constraints/BicValidator.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_intl::countries::Countries;

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::iban::remove_spaces;
use crate::constraints::intl_code::intl_error;
use crate::constraints::{ClassName, Common, expect_constraint, property_path_value};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};

/// The named arguments of `new Bic(...)`.
#[derive(Debug, Clone, Default)]
pub struct BicOptions {
    pub message: Option<String>,
    pub iban: Option<String>,
    pub iban_property_path: Option<String>,
    pub iban_message: Option<String>,
    pub common: Common,
    pub mode: Option<String>,
}

/// `Bic`.
#[derive(Debug, Clone, PartialEq)]
pub struct Bic {
    pub base: ConstraintBase,
    pub message: String,
    pub iban_message: String,
    pub iban: Option<String>,
    pub iban_property_path: Option<String>,
    pub mode: String,
}

impl Bic {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Bic";

    pub const VALIDATION_MODE_STRICT: &'static str = "strict";
    pub const VALIDATION_MODE_CASE_INSENSITIVE: &'static str = "case-insensitive";

    pub const VALIDATION_MODES: &'static [&'static str] = &[
        Self::VALIDATION_MODE_STRICT,
        Self::VALIDATION_MODE_CASE_INSENSITIVE,
    ];

    pub const INVALID_LENGTH_ERROR: &'static str = "66dad313-af0b-4214-8566-6c799be9789c";
    pub const INVALID_CHARACTERS_ERROR: &'static str = "f424c529-7add-4417-8f2d-4b656e4833e2";
    pub const INVALID_COUNTRY_CODE_ERROR: &'static str = "1ce76f8d-3c1f-451c-9e62-fe9c3ed486ae";
    pub const INVALID_CASE_ERROR: &'static str = "11884038-3312-4ae5-9d04-699f782130c7";
    pub const INVALID_IBAN_COUNTRY_CODE_ERROR: &'static str =
        "29a2c3bb-587b-4996-b6f5-53081364cea5";

    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::INVALID_LENGTH_ERROR, "INVALID_LENGTH_ERROR"),
        (Self::INVALID_CHARACTERS_ERROR, "INVALID_CHARACTERS_ERROR"),
        (
            Self::INVALID_COUNTRY_CODE_ERROR,
            "INVALID_COUNTRY_CODE_ERROR",
        ),
        (Self::INVALID_CASE_ERROR, "INVALID_CASE_ERROR"),
        (
            Self::INVALID_IBAN_COUNTRY_CODE_ERROR,
            "INVALID_IBAN_COUNTRY_CODE_ERROR",
        ),
    ];

    /// `new Bic(...)`.
    pub fn new(options: BicOptions) -> Result<Self, Error> {
        if let Some(mode) = &options.mode
            && !Self::VALIDATION_MODES.contains(&mode.as_str())
        {
            return Err(Error::new(
                Class::InvalidArgument,
                "The \"mode\" parameter value is not valid.",
            ));
        }

        let constraint = Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            message: options.message.unwrap_or_else(|| {
                "This is not a valid Business Identifier Code (BIC).".to_owned()
            }),
            iban_message: options.iban_message.unwrap_or_else(|| {
                "This Business Identifier Code (BIC) is not associated with IBAN {{ iban }}."
                    .to_owned()
            }),
            iban: options.iban,
            iban_property_path: options.iban_property_path,
            mode: options
                .mode
                .unwrap_or_else(|| Self::VALIDATION_MODE_STRICT.to_owned()),
        };

        if constraint.iban.is_some() && constraint.iban_property_path.is_some() {
            return Err(Error::new(
                Class::ConstraintDefinition,
                "The \"iban\" and \"ibanPropertyPath\" options of the Bic constraint cannot be used at the same time.",
            ));
        }

        Ok(constraint)
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("ibanMessage", Value::from(self.iban_message.as_str()));
        properties.insert(
            "iban",
            self.iban.as_deref().map_or(Value::Null, Value::from),
        );
        properties.insert(
            "ibanPropertyPath",
            self.iban_property_path
                .as_deref()
                .map_or(Value::Null, Value::from),
        );
        properties.insert("mode", Value::from(self.mode.as_str()));
        properties
    }
}

impl ClassName for Bic {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Bic {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// Reference: <https://www.iban.com/structure>
const BIC_COUNTRY_TO_IBAN_COUNTRY_MAP: &[(&str, &str)] = &[
    // FR includes:
    ("GF", "FR"), // French Guiana
    ("PF", "FR"), // French Polynesia
    ("TF", "FR"), // French Southern Territories
    ("GP", "FR"), // Guadeloupe
    ("MQ", "FR"), // Martinique
    ("YT", "FR"), // Mayotte
    ("NC", "FR"), // New Caledonia
    ("RE", "FR"), // Reunion
    ("BL", "FR"), // Saint Barthelemy
    ("MF", "FR"), // Saint Martin (French part)
    ("PM", "FR"), // Saint Pierre and Miquelon
    ("WF", "FR"), // Wallis and Futuna Islands
    // GB includes:
    ("JE", "GB"), // Jersey
    ("IM", "GB"), // Isle of Man
    ("GG", "GB"), // Guernsey
    ("VG", "GB"), // British Virgin Islands
    // FI includes:
    ("AX", "FI"), // Aland Islands
    // ES includes:
    ("IC", "ES"), // Canary Islands
    ("EA", "ES"), // Ceuta and Melilla
];

/// `self::BIC_COUNTRY_TO_IBAN_COUNTRY_MAP[$bicCountryCode] ?? null`.
fn iban_country_of(bic_country_code: &[u8]) -> Option<&'static str> {
    BIC_COUNTRY_TO_IBAN_COUNTRY_MAP
        .iter()
        .find(|(bic, _)| bic.as_bytes() == bic_country_code)
        .map(|(_, iban)| *iban)
}

/// `substr($string, $offset, $length)` for a non-negative offset.
fn substr(string: &[u8], offset: usize, length: usize) -> &[u8] {
    let start = offset.min(string.len());
    let end = offset.saturating_add(length).min(string.len());
    &string[start..end]
}

/// `BicValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct BicValidator;

impl BicValidator {
    /// `bicAndIbanCountriesMatch()`.
    fn bic_and_iban_countries_match(bic_country_code: &[u8], iban_country_code: &[u8]) -> bool {
        iban_country_code == bic_country_code
            || iban_country_of(bic_country_code).map(str::as_bytes) == Some(iban_country_code)
    }
}

impl ConstraintValidatorInterface for BicValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Bic>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !value.is_scalar_or_stringable() {
            return Err(Error::unexpected_value(value, "string"));
        }

        let formatted = format_value(value, Format::NONE);
        let violation = |context: &mut ExecutionContext, code: &str| -> Result<(), Error> {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter("{{ value }}", formatted.clone())
                .set_code(code)
                .add_violation()
        };

        let string = value
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));
        let canonicalize: Vec<u8> = string
            .as_bytes()
            .iter()
            .copied()
            .filter(|&byte| byte != b' ')
            .collect();

        // the bic must be either 8 or 11 characters long
        if ![8, 11].contains(&canonicalize.len()) {
            return violation(context, Bic::INVALID_LENGTH_ERROR);
        }

        // must contain alphanumeric values only
        if !canonicalize.iter().all(u8::is_ascii_alphanumeric) {
            return violation(context, Bic::INVALID_CHARACTERS_ERROR);
        }

        let mut bic_country_code = substr(&canonicalize, 4, 2).to_vec();
        if constraint.mode == Bic::VALIDATION_MODE_CASE_INSENSITIVE {
            bic_country_code.make_ascii_uppercase();
        }
        let known = iban_country_of(&bic_country_code).is_some()
            || match std::str::from_utf8(&bic_country_code) {
                Ok(code) => Countries::exists(code).map_err(|error| intl_error(&error))?,
                Err(_) => false,
            };
        if !known {
            return violation(context, Bic::INVALID_COUNTRY_CODE_ERROR);
        }

        // should contain uppercase characters only in strict mode
        if constraint.mode == Bic::VALIDATION_MODE_STRICT
            && canonicalize.to_ascii_uppercase() != canonicalize
        {
            return violation(context, Bic::INVALID_CASE_ERROR);
        }

        // check against an IBAN
        let given = || constraint.iban.as_deref().map(Value::from);
        let iban = match constraint.iban_property_path.as_deref() {
            Some(path) if !path.is_empty() => {
                property_path_value(context, path, Bic::CLASS)?.or_else(given)
            }
            _ => given(),
        };
        let Some(iban) = iban.filter(Value::is_truthy) else {
            return Ok(());
        };
        let iban = iban
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));
        // Same canonical form as the Iban constraint: no spaces and uppercase
        let canonical = remove_spaces(iban.as_bytes()).to_ascii_uppercase();
        let iban_country_code = substr(&canonical, 0, 2);
        if !iban_country_code.is_empty()
            && iban_country_code.iter().all(u8::is_ascii_alphabetic)
            && !Self::bic_and_iban_countries_match(&bic_country_code, iban_country_code)
        {
            context
                .build_violation(constraint.iban_message.as_str())?
                .set_parameter("{{ value }}", formatted)
                .set_parameter("{{ iban }}", Value::String(iban))
                .set_code(Bic::INVALID_IBAN_COUNTRY_CODE_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}
