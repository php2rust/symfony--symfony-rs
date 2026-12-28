//! Port of Symfony\Component\Validator\Constraints\Expression.php,
//! ExpressionValidator.php and ExpressionLanguageProvider.php: an
//! expression of symfony/expression-language, evaluated with `value`,
//! `this`, `context` and the constraint's `values`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Expression.php Constraints/ExpressionValidator.php Constraints/ExpressionLanguageProvider.php

use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use symfony_expression_language::application_constants;
use symfony_expression_language::expression::{Expression as ExpressionObject, ExpressionInput};
use symfony_expression_language::expression_function::{
    ExpressionFunction, ExpressionFunctionProvider,
};
use symfony_expression_language::expression_language::ExpressionLanguage;
use symfony_expression_language::syntax_error::Error as ExpressionError;

use crate::constraint::{Constraint, ConstraintBase, Target, Targets};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::context_object::{ContextObject, with_context_object};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};
use crate::groups::Groups;
use crate::validator::Constraints;

/// The `$expression` option: a string or an `Expression` object of
/// symfony/expression-language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpressionSource {
    String(PhpString),
    Object(ExpressionObject),
}

impl ExpressionSource {
    /// The expression as expression-language reads it.
    pub fn input(&self) -> ExpressionInput {
        match self {
            Self::String(source) => ExpressionInput::from(source.clone()),
            Self::Object(expression) => ExpressionInput::from(expression),
        }
    }

    /// The option as a PHP value.
    pub fn to_value(&self) -> Value {
        match self {
            Self::String(source) => Value::String(source.clone()),
            Self::Object(expression) => {
                Value::String(ExpressionInput::from(expression).source().clone())
            }
        }
    }
}

impl From<&str> for ExpressionSource {
    fn from(source: &str) -> Self {
        Self::String(PhpString::from(source))
    }
}

/// The named arguments of `new Expression(...)`.
#[derive(Debug, Clone, Default)]
pub struct ExpressionOptions {
    pub expression: Option<ExpressionSource>,
    pub message: Option<String>,
    pub values: Option<PhpArray>,
    pub negate: Option<bool>,
    pub common: Common,
}

/// `Expression`.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_field_names,
    reason = "upstream's property is `$expression`"
)]
pub struct Expression {
    pub base: ConstraintBase,
    pub message: String,
    pub expression: ExpressionSource,
    pub values: PhpArray,
    pub negate: bool,
}

impl Expression {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Expression";

    pub const EXPRESSION_FAILED_ERROR: &'static str = "6b3befbc-2f01-4ddf-be21-b57898905284";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] =
        &[(Self::EXPRESSION_FAILED_ERROR, "EXPRESSION_FAILED_ERROR")];

    /// `new Expression(...)`.
    ///
    /// # Errors
    ///
    /// `MissingOptionsException` without an expression.
    pub fn new(options: ExpressionOptions) -> Result<Self, Error> {
        let Some(expression) = options.expression else {
            return Err(Error::new(
                Class::MissingOptions(vec!["expression".to_owned()]),
                format!(
                    "The options \"expression\" must be set for constraint \"{}\".",
                    Self::CLASS
                ),
            ));
        };
        Ok(Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            message: options
                .message
                .unwrap_or_else(|| "This value is not valid.".to_owned()),
            expression,
            values: options.values.unwrap_or_default(),
            negate: options.negate.unwrap_or(true),
        })
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("expression", self.expression.to_value());
        properties.insert("values", Value::Array(self.values.clone()));
        properties.insert("negate", Value::Bool(self.negate));
        properties
    }
}

impl ClassName for Expression {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Expression {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }

    fn get_targets(&self) -> Targets {
        Targets::List(vec![Target::Class, Target::Property])
    }

    fn validated_by(&self) -> String {
        "validator.expression".to_owned()
    }
});

/// An expression-language exception as the validator passes it on.
pub(crate) fn expression_error(error: &ExpressionError) -> Error {
    Error::php(Thrown::new(
        error.class().name(),
        error.message().clone(),
        0,
    ))
}

/// The variables an expression of `Expression` and `When` sees: the
/// constraint's `values`, then `value` and `this` (`context` is added
/// by [`with_context_object`]).
pub(crate) fn variables(values: &PhpArray, value: &Value, context: &ExecutionContext) -> PhpArray {
    let mut variables = values.clone();
    variables.insert("value", value.clone());
    variables.insert(
        "this",
        context
            .get_object()
            .map_or(Value::Null, |object| Value::Object(object.clone())),
    );
    variables
}

/// `ExpressionValidator`.
#[derive(Debug, Clone, Default)]
pub struct ExpressionValidator {
    language: OnceLock<Arc<ExpressionLanguage>>,
}

impl ExpressionValidator {
    /// `new ExpressionValidator($expressionLanguage)`.
    pub fn with_language(language: Arc<ExpressionLanguage>) -> Self {
        Self {
            language: OnceLock::from(language),
        }
    }

    /// `getExpressionLanguage()`: by default one with the
    /// [`ExpressionLanguageProvider`].
    fn language(&self) -> Result<&Arc<ExpressionLanguage>, Error> {
        if let Some(language) = self.language.get() {
            return Ok(language);
        }
        let mut language = default_language()?;
        language
            .register_provider(&ExpressionLanguageProvider)
            .map_err(|error| expression_error(&error))?;
        Ok(self.language.get_or_init(|| Arc::new(language)))
    }
}

impl ConstraintValidatorInterface for ExpressionValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Expression>(constraint)?;
        let language = self.language()?;
        let mut variables = variables(&constraint.values, value, context);

        let result = with_context_object(context, |context| {
            variables.insert("context", context);
            language
                .evaluate(constraint.expression.input(), &variables)
                .map_err(|error| expression_error(&error))
        })?;

        if constraint.negate ^ result.is_truthy() {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter("{{ value }}", format_value(value, Format::OBJECT_TO_STRING))
                .set_code(Expression::EXPRESSION_FAILED_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}

/// `new ExpressionLanguage(null, [new ConstantFunctionProvider(['*',
/// '*::*'])])`: `constant()` and `enum()` read
/// [`application_constants`].
pub(crate) fn default_language() -> Result<ExpressionLanguage, Error> {
    application_constants::provider()
        .and_then(|provider| ExpressionLanguage::with(None, &[&provider]))
        .map_err(|error| expression_error(&error))
}

/// `ExpressionLanguageProvider`: the `is_valid()` function.
#[derive(Debug, Clone, Copy, Default)]
pub struct ExpressionLanguageProvider;

impl ExpressionFunctionProvider for ExpressionLanguageProvider {
    fn functions(&self) -> Result<Vec<ExpressionFunction>, ExpressionError> {
        Ok(vec![ExpressionFunction::new(
            "is_valid",
            |arguments| {
                let mut source =
                    b"(0 === $context->getValidator()->inContext($context)->validate(".to_vec();
                for (i, argument) in arguments.iter().enumerate() {
                    if i > 0 {
                        source.extend_from_slice(b", ");
                    }
                    source.extend_from_slice(argument.as_bytes());
                }
                source.extend_from_slice(b")->getViolations()->count())");
                Ok(PhpString::from(source))
            },
            |variables, arguments| {
                is_valid(variables, arguments).map_err(|error| error.to_thrown().into())
            },
        )])
    }
}

/// `0 === $variables['context']->getValidator()->inContext(
/// $variables['context'])->validate(...$arguments)->getViolations()
/// ->count()`.
fn is_valid(variables: &PhpArray, arguments: &[Value]) -> Result<Value, Error> {
    let Some(Value::Object(object)) = variables.get(&Key::from("context")) else {
        return Err(Error::php(Thrown::new(
            "Error",
            "Call to a member function getValidator() on null",
            0,
        )));
    };
    let Some(context) = object.downcast_ref::<ContextObject>() else {
        return Err(Error::php(Thrown::new(
            "Error",
            format!(
                "Call to undefined method {}::getValidator()",
                object.class()
            ),
            0,
        )));
    };
    let value = arguments.first().cloned().unwrap_or(Value::Null);
    let constraints = match arguments.get(1) {
        Some(constraints) => Constraints::from_value(constraints)?,
        None => None,
    };
    let groups = match arguments.get(2) {
        Some(groups) => Groups::from_value(groups)?,
        None => None,
    };
    let mut context = context.lock()?;
    let validator = context.get_validator();
    let mut contextual = validator.in_context(&mut context);
    contextual.validate(&value, constraints, groups)?;
    Ok(Value::Bool(contextual.get_violations().count() == 0))
}
