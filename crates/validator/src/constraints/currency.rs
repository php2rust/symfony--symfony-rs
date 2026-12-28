//! Port of Symfony\Component\Validator\Constraints\Currency.php and
//! CurrencyValidator.php: a currency code that symfony/intl's `Currencies` knows.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Currency.php Constraints/CurrencyValidator.php

use php2rs_compatibility_tools::value::Value;
use symfony_intl::currencies::Currencies;

use crate::constraint::Constraint;
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::intl_code::validate_code;
use crate::constraints::{expect_constraint, message_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

message_constraint!(
    /// `Currency`.
    Currency,
    "Currency",
    "This value is not a valid currency.",
    [(
        NO_SUCH_CURRENCY_ERROR,
        "69945ac1-2db4-405f-bec7-d2772f73df52"
    )]
);

/// `CurrencyValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CurrencyValidator;

impl ConstraintValidatorInterface for CurrencyValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Currency>(constraint)?;
        validate_code(
            value,
            context,
            &constraint.message,
            Currency::NO_SUCH_CURRENCY_ERROR,
            Currencies::exists,
        )
    }
}
