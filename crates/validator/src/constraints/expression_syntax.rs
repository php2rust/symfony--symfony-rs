//! Port of Symfony\Component\Validator\Constraints\ExpressionSyntax.php
//! and ExpressionSyntaxValidator.php: a string that symfony/expression-
//! language can parse, with only the allowed variables.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/ExpressionSyntax.php Constraints/ExpressionSyntaxValidator.php

use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_expression_language::{
    Class as ExpressionClass, ExpressionLanguage, IGNORE_UNKNOWN_VARIABLES,
};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::expression::{default_language, expression_error};
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

/// The named arguments of `new ExpressionSyntax(...)`.
#[derive(Debug, Clone, Default)]
pub struct ExpressionSyntaxOptions {
    pub message: Option<String>,
    pub service: Option<String>,
    pub allowed_variables: Option<Vec<String>>,
    pub common: Common,
}

/// `ExpressionSyntax`.
#[derive(Debug, Clone, PartialEq)]
pub struct ExpressionSyntax {
    pub base: ConstraintBase,
    pub message: String,
    pub service: Option<String>,
    pub allowed_variables: Option<Vec<String>>,
}

impl ExpressionSyntax {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\ExpressionSyntax";

    pub const EXPRESSION_SYNTAX_ERROR: &'static str = "e219aa22-8b11-48ec-81a0-fc07cdb0e13f";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] =
        &[(Self::EXPRESSION_SYNTAX_ERROR, "EXPRESSION_SYNTAX_ERROR")];

    /// `new ExpressionSyntax(...)`.
    pub fn new(options: ExpressionSyntaxOptions) -> Self {
        Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            message: options
                .message
                .unwrap_or_else(|| "This value should be a valid expression.".to_owned()),
            service: options.service,
            allowed_variables: options.allowed_variables,
        }
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert(
            "service",
            self.service.as_deref().map_or(Value::Null, Value::from),
        );
        properties.insert(
            "allowedVariables",
            self.allowed_variables
                .as_ref()
                .map_or(Value::Null, |names| {
                    Value::Array(PhpArray::list(
                        names.iter().map(|name| Value::from(name.as_str())),
                    ))
                }),
        );
        properties
    }
}

impl ClassName for ExpressionSyntax {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(ExpressionSyntax {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }

    fn validated_by(&self) -> String {
        self.service
            .clone()
            .unwrap_or_else(|| format!("{}Validator", Self::CLASS))
    }
});

/// `ExpressionSyntaxValidator`.
#[derive(Debug, Clone, Default)]
pub struct ExpressionSyntaxValidator {
    language: OnceLock<Arc<ExpressionLanguage>>,
}

impl ExpressionSyntaxValidator {
    /// `new ExpressionSyntaxValidator($expressionLanguage)`.
    pub fn with_language(language: Arc<ExpressionLanguage>) -> Self {
        Self {
            language: OnceLock::from(language),
        }
    }
}

impl ConstraintValidatorInterface for ExpressionSyntaxValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<ExpressionSyntax>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        let expression = match value {
            Value::String(expression) => expression.clone(),
            Value::Object(object) if object.is_stringable() => object
                .to_php_string()
                .unwrap_or_else(|| PhpString::from("")),
            _ => return Err(Error::unexpected_value(value, "string")),
        };

        let language = if let Some(language) = self.language.get() {
            language
        } else {
            let language = Arc::new(default_language()?);
            self.language.get_or_init(|| language)
        };

        let linted = match &constraint.allowed_variables {
            None => language.lint(
                expression.clone(),
                &PhpArray::new(),
                IGNORE_UNKNOWN_VARIABLES,
            ),
            Some(names) => language.lint(
                expression.clone(),
                &PhpArray::list(names.iter().map(|name| Value::from(name.as_str()))),
                0,
            ),
        };

        match linted {
            Ok(()) => Ok(()),
            Err(error) if error.is_a(&ExpressionClass::SyntaxError) => context
                .build_violation(constraint.message.as_str())?
                .set_parameter(
                    "{{ syntax_error }}",
                    format_value(&Value::String(error.message().clone()), Format::NONE),
                )
                .set_invalid_value(Value::String(expression))
                .set_code(ExpressionSyntax::EXPRESSION_SYNTAX_ERROR)
                .add_violation(),
            Err(error) => Err(expression_error(&error)),
        }
    }
}
