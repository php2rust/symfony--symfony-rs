//! Port of Symfony\Component\Validator\Constraints\Language.php and
//! LanguageValidator.php: a language code that symfony/intl's `Languages` knows.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Language.php Constraints/LanguageValidator.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_intl::languages::Languages;

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::intl_code::validate_code;
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

/// The named arguments of `new Language(...)`.
#[derive(Debug, Clone, Default)]
pub struct LanguageOptions {
    pub message: Option<String>,
    pub alpha3: Option<bool>,
    pub common: Common,
}

/// `Language`.
#[derive(Debug, Clone, PartialEq)]
pub struct Language {
    pub base: ConstraintBase,
    pub message: String,
    pub alpha3: bool,
}

impl Language {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Language";

    pub const NO_SUCH_LANGUAGE_ERROR: &'static str = "ee65fec4-9a20-4202-9f39-ca558cd7bdf7";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] =
        &[(Self::NO_SUCH_LANGUAGE_ERROR, "NO_SUCH_LANGUAGE_ERROR")];

    /// `new Language(...)`.
    pub fn new(options: LanguageOptions) -> Self {
        Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            message: options
                .message
                .unwrap_or_else(|| "This value is not a valid language.".to_owned()),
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

impl ClassName for Language {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Language {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `LanguageValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct LanguageValidator;

impl ConstraintValidatorInterface for LanguageValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Language>(constraint)?;
        let exists = if constraint.alpha3 {
            Languages::alpha3_code_exists
        } else {
            Languages::exists
        };
        validate_code(
            value,
            context,
            &constraint.message,
            Language::NO_SUCH_LANGUAGE_ERROR,
            exists,
        )
    }
}
