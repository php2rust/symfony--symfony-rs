//! Port of Symfony\Component\Validator\Constraints\PasswordStrength.php
//! and PasswordStrengthValidator.php: a password whose estimated strength
//! reaches a minimum score.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/PasswordStrength.php Constraints/PasswordStrengthValidator.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};

/// The named arguments of `new PasswordStrength(...)`.
#[derive(Debug, Clone, Default)]
pub struct PasswordStrengthOptions {
    pub min_score: Option<i64>,
    pub message: Option<String>,
    pub common: Common,
}

/// `PasswordStrength`.
#[derive(Debug, Clone, PartialEq)]
pub struct PasswordStrength {
    pub base: ConstraintBase,
    pub message: String,
    /// The minimum strength, one of the `STRENGTH_*` constants from 1.
    pub min_score: i64,
}

impl PasswordStrength {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\PasswordStrength";

    pub const STRENGTH_VERY_WEAK: i64 = 0;
    pub const STRENGTH_WEAK: i64 = 1;
    pub const STRENGTH_MEDIUM: i64 = 2;
    pub const STRENGTH_STRONG: i64 = 3;
    pub const STRENGTH_VERY_STRONG: i64 = 4;

    pub const PASSWORD_STRENGTH_ERROR: &'static str = "4234df00-45dd-49a4-b303-a75dbf8b10d8";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] =
        &[(Self::PASSWORD_STRENGTH_ERROR, "PASSWORD_STRENGTH_ERROR")];

    /// `new PasswordStrength(...)`.
    ///
    /// # Errors
    ///
    /// A `ConstraintDefinitionException` for a minimum score outside 1-4.
    pub fn new(options: PasswordStrengthOptions) -> Result<Self, Error> {
        let min_score = options.min_score.unwrap_or(Self::STRENGTH_MEDIUM);
        let constraint = Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            message: options.message.unwrap_or_else(|| {
                "The password strength is too low. Please use a stronger password.".to_owned()
            }),
            min_score,
        };
        if !(1..=4).contains(&min_score) {
            return Err(Error::new(
                Class::ConstraintDefinition,
                format!(
                    "The parameter \"minScore\" of the \"{}\" constraint must be an integer between 1 and 4.",
                    Self::CLASS
                ),
            ));
        }
        Ok(constraint)
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("minScore", Value::Int(self.min_score));
        properties
    }
}

impl ClassName for PasswordStrength {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(PasswordStrength {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// A password strength estimator: the password's bytes to a
/// `PasswordStrength::STRENGTH_*` score.
pub type Estimator = Arc<dyn Fn(&[u8]) -> i64 + Send + Sync>;

/// `PasswordStrengthValidator`.
#[derive(Clone, Default)]
pub struct PasswordStrengthValidator {
    password_strength_estimator: Option<Estimator>,
}

impl fmt::Debug for PasswordStrengthValidator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PasswordStrengthValidator")
            .field(
                "password_strength_estimator",
                &self.password_strength_estimator.is_some(),
            )
            .finish()
    }
}

impl PasswordStrengthValidator {
    /// `new PasswordStrengthValidator($passwordStrengthEstimator)`.
    pub fn new(password_strength_estimator: Option<Estimator>) -> Self {
        Self {
            password_strength_estimator,
        }
    }

    /// `PasswordStrengthValidator::estimateStrength($password)`: the
    /// entropy of the distinct bytes and the character classes they come
    /// from.
    pub fn estimate_strength(password: &[u8]) -> i64 {
        let length = password.len();
        if length == 0 {
            return PasswordStrength::STRENGTH_VERY_WEAK;
        }
        let mut counts = [0_usize; 256];
        for &byte in password {
            counts[usize::from(byte)] += 1;
        }
        let distinct: Vec<u8> = (0..=255_u8)
            .filter(|&b| counts[usize::from(b)] > 0)
            .collect();
        let chars = distinct.len();

        let (mut control, mut digit, mut upper, mut lower, mut symbol, mut other) =
            (0_u32, 0_u32, 0_u32, 0_u32, 0_u32, 0_u32);
        for chr in distinct {
            match chr {
                0..32 | 127 => control = 33,
                b'0'..=b'9' => digit = 10,
                b'A'..=b'Z' => upper = 26,
                b'a'..=b'z' => lower = 26,
                128.. => other = 128,
                _ => symbol = 33,
            }
        }

        let pool = lower + upper + digit + symbol + control + other;
        let log2 = |x: f64| x.ln() / 2_f64.ln();
        #[expect(
            clippy::cast_precision_loss,
            reason = "PHP converts the int lengths to float the same way"
        )]
        let entropy =
            (chars as f64) * log2(f64::from(pool)) + ((length - chars) as f64) * log2(chars as f64);

        match entropy {
            e if e >= 120.0 => PasswordStrength::STRENGTH_VERY_STRONG,
            e if e >= 100.0 => PasswordStrength::STRENGTH_STRONG,
            e if e >= 80.0 => PasswordStrength::STRENGTH_MEDIUM,
            e if e >= 60.0 => PasswordStrength::STRENGTH_WEAK,
            _ => PasswordStrength::STRENGTH_VERY_WEAK,
        }
    }
}

impl ConstraintValidatorInterface for PasswordStrengthValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<PasswordStrength>(constraint)?;

        if value.is_null() {
            return Ok(());
        }

        let password: PhpString = match value {
            Value::String(string) => string.clone(),
            Value::Object(object) if object.is_stringable() => object
                .to_php_string()
                .unwrap_or_else(|| PhpString::from("")),
            _ => return Err(Error::unexpected_value(value, "string")),
        };
        let strength = match &self.password_strength_estimator {
            Some(estimator) => estimator(password.as_bytes()),
            None => Self::estimate_strength(password.as_bytes()),
        };

        if strength < constraint.min_score {
            context
                .build_violation(constraint.message.as_str())?
                .set_code(PasswordStrength::PASSWORD_STRENGTH_ERROR)
                .set_parameter("{{ strength }}", Value::Int(strength))
                .add_violation()?;
        }
        Ok(())
    }
}
