//! Port of Symfony\Component\Validator\Constraints\CardScheme.php and
//! CardSchemeValidator.php: a card number matches the number format of one
//! of the given card schemes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/CardScheme.php Constraints/CardSchemeValidator.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::range::value_is_numeric;
use crate::constraints::regex::preg_match;
use crate::constraints::{ClassName, Common, Names, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};

/// `CardScheme`.
#[derive(Debug, Clone, PartialEq)]
pub struct CardScheme {
    pub base: ConstraintBase,
    pub message: String,
    pub schemes: Names,
}

impl CardScheme {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\CardScheme";
    pub const AMEX: &'static str = "AMEX";
    pub const CHINA_UNIONPAY: &'static str = "CHINA_UNIONPAY";
    pub const DINERS: &'static str = "DINERS";
    pub const DISCOVER: &'static str = "DISCOVER";
    pub const INSTAPAYMENT: &'static str = "INSTAPAYMENT";
    pub const JCB: &'static str = "JCB";
    pub const LASER: &'static str = "LASER";
    pub const MAESTRO: &'static str = "MAESTRO";
    pub const MASTERCARD: &'static str = "MASTERCARD";
    pub const MIR: &'static str = "MIR";
    pub const UATP: &'static str = "UATP";
    pub const VISA: &'static str = "VISA";

    pub const NOT_NUMERIC_ERROR: &'static str = "a2ad9231-e827-485f-8a1e-ef4d9a6d5c2e";
    pub const INVALID_FORMAT_ERROR: &'static str = "a8faedbf-1c2f-4695-8d22-55783be8efed";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::NOT_NUMERIC_ERROR, "NOT_NUMERIC_ERROR"),
        (Self::INVALID_FORMAT_ERROR, "INVALID_FORMAT_ERROR"),
    ];

    /// `new CardScheme($schemes, $message, $groups, $payload)`.
    pub fn new(
        schemes: Option<Names>,
        message: Option<&str>,
        common: Common,
    ) -> Result<Self, Error> {
        let Some(schemes) = schemes else {
            return Err(Error::new(
                Class::MissingOptions(vec!["schemes".to_owned()]),
                format!(
                    "The options \"schemes\" must be set for constraint \"{}\".",
                    Self::CLASS
                ),
            ));
        };
        Ok(Self {
            base: ConstraintBase::new(common.groups, common.payload),
            message: message
                .unwrap_or("Unsupported card type or invalid card number.")
                .to_owned(),
            schemes,
        })
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("schemes", self.schemes.to_value());
        properties
    }
}

impl ClassName for CardScheme {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(CardScheme {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `CardSchemeValidator::$schemes`: the number patterns of each scheme.
const SCHEMES: &[(&str, &[&str])] = &[
    // American Express card numbers start with 34 or 37 and have 15 digits.
    (CardScheme::AMEX, &["/^3[47][0-9]{13}$/D"]),
    // China UnionPay cards start with 62 and have between 16 and 19 digits.
    // Please note that these cards do not follow Luhn Algorithm as a checksum.
    (CardScheme::CHINA_UNIONPAY, &["/^62[0-9]{14,17}$/D"]),
    // Diners Club card numbers begin with 300 through 305, 36 or 38. All
    // have 14 digits. There are Diners Club cards that begin with 5 and
    // have 16 digits. These are a joint venture between Diners Club and
    // MasterCard, and should be processed like a MasterCard.
    (CardScheme::DINERS, &["/^3(?:0[0-5]|[68][0-9])[0-9]{11}$/D"]),
    // Discover card numbers begin with 6011, 622126 through 622925, 644
    // through 649 or 65. All have 16 digits.
    (
        CardScheme::DISCOVER,
        &[
            "/^6011[0-9]{12}$/D",
            "/^64[4-9][0-9]{13}$/D",
            "/^65[0-9]{14}$/D",
            "/^622(12[6-9]|1[3-9][0-9]|[2-8][0-9][0-9]|9[01][0-9]|92[0-5])[0-9]{10}$/D",
        ],
    ),
    // InstaPayment cards begin with 637 through 639 and have 16 digits.
    (CardScheme::INSTAPAYMENT, &["/^63[7-9][0-9]{13}$/D"]),
    // JCB cards beginning with 2131 or 1800 have 15 digits.
    // JCB cards beginning with 35 have 16 digits.
    (CardScheme::JCB, &["/^(?:2131|1800|35[0-9]{3})[0-9]{11}$/D"]),
    // Laser cards begin with either 6304, 6706, 6709 or 6771 and have
    // between 16 and 19 digits.
    (CardScheme::LASER, &["/^(6304|670[69]|6771)[0-9]{12,15}$/D"]),
    // Maestro international cards begin with 675900..675999 and have
    // between 12 and 19 digits. Maestro UK cards begin with either
    // 500000..509999 or 560000..699999 and have between 12 and 19 digits.
    (
        CardScheme::MAESTRO,
        &[
            "/^(6759[0-9]{2})[0-9]{6,13}$/D",
            "/^(50[0-9]{4})[0-9]{6,13}$/D",
            "/^5[6-9][0-9]{10,17}$/D",
            "/^6[0-9]{11,18}$/D",
        ],
    ),
    // All MasterCard numbers start with the numbers 51 through 55. All have
    // 16 digits. October 2016 MasterCard numbers can also start with 222100
    // through 272099.
    (
        CardScheme::MASTERCARD,
        &[
            "/^5[1-5][0-9]{14}$/D",
            "/^2(22[1-9][0-9]{12}|2[3-9][0-9]{13}|[3-6][0-9]{14}|7[0-1][0-9]{13}|720[0-9]{12})$/D",
        ],
    ),
    // Payment system MIR numbers start with 220, then 1 digit from 0 to 4,
    // then between 12 and 15 digits
    (CardScheme::MIR, &["/^220[0-4][0-9]{12,15}$/D"]),
    // All UATP card numbers start with a 1 and have a length of 15 digits.
    (CardScheme::UATP, &["/^1[0-9]{14}$/D"]),
    // All Visa card numbers start with a 4 and have a length of 13, 16, or
    // 19 digits.
    (CardScheme::VISA, &["/^4([0-9]{12}|[0-9]{15}|[0-9]{18})$/D"]),
];

/// `CardSchemeValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CardSchemeValidator;

impl ConstraintValidatorInterface for CardSchemeValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<CardScheme>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !value_is_numeric(value) {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter("{{ value }}", format_value(value, Format::NONE))
                .set_code(CardScheme::NOT_NUMERIC_ERROR)
                .add_violation()?;
            return Ok(());
        }

        let subject = value.to_php_string().unwrap_or_else(|| PhpString::from(""));
        let schemes = constraint.schemes.as_slice();
        // array_intersect_key() keeps the order of the validator's schemes
        for (_, regexes) in SCHEMES
            .iter()
            .filter(|(name, _)| schemes.iter().any(|scheme| scheme == name))
        {
            for regex in *regexes {
                if preg_match(regex, subject.as_bytes())? == Some(true) {
                    return Ok(());
                }
            }
        }

        context
            .build_violation(constraint.message.as_str())?
            .set_parameter("{{ value }}", format_value(value, Format::NONE))
            .set_code(CardScheme::INVALID_FORMAT_ERROR)
            .add_violation()?;
        Ok(())
    }
}
