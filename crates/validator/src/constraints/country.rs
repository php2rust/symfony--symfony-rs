//! Port of Symfony\Component\Validator\Constraints\Country.php and
//! CountryValidator.php: a country code that symfony/intl's `Countries` knows.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Country.php Constraints/CountryValidator.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_intl::countries::Countries;

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::intl_code::validate_code;
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

/// The named arguments of `new Country(...)`.
#[derive(Debug, Clone, Default)]
pub struct CountryOptions {
    pub message: Option<String>,
    pub alpha3: Option<bool>,
    pub common: Common,
}

/// `Country`.
#[derive(Debug, Clone, PartialEq)]
pub struct Country {
    pub base: ConstraintBase,
    pub message: String,
    pub alpha3: bool,
}

impl Country {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Country";

    pub const NO_SUCH_COUNTRY_ERROR: &'static str = "8f900c12-61bd-455d-9398-996cd040f7f0";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] =
        &[(Self::NO_SUCH_COUNTRY_ERROR, "NO_SUCH_COUNTRY_ERROR")];

    /// `new Country(...)`.
    pub fn new(options: CountryOptions) -> Self {
        Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            message: options
                .message
                .unwrap_or_else(|| "This value is not a valid country.".to_owned()),
            alpha3: options.alpha3.unwrap_or(false),
        }
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("alpha3", Value::Bool(self.alpha3));
        properties
    }
}

impl ClassName for Country {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Country {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `CountryValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CountryValidator;

impl ConstraintValidatorInterface for CountryValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Country>(constraint)?;
        let exists = if constraint.alpha3 {
            Countries::alpha3_code_exists
        } else {
            Countries::exists
        };
        validate_code(
            value,
            context,
            &constraint.message,
            Country::NO_SUCH_COUNTRY_ERROR,
            exists,
        )
    }
}
