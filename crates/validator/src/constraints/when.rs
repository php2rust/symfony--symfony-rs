//! Port of Symfony\Component\Validator\Constraints\When.php and
//! WhenValidator.php: the nested constraints when an expression (or a
//! closure given the object) is true, the `otherwise` ones when it is
//! false.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/When.php Constraints/WhenValidator.php

use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use symfony_expression_language::ExpressionLanguage;

use crate::ConstraintRef;
use crate::constraint::{Constraint, ConstraintBase, Target, Targets, constraints_eq};
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::composite::{self, Nested};
use crate::constraints::expression::{
    ExpressionSource, default_language, expression_error, variables,
};
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::context_object::with_context_object;
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};
use crate::validator::Constraints;

/// The `$expression` option: an expression, or a `\Closure` (a
/// php-value [`Closure`] object) that is given the object.
#[derive(Debug, Clone)]
pub enum WhenExpression {
    Expression(ExpressionSource),
    Closure(Object),
}

impl WhenExpression {
    /// A closure as the condition.
    pub fn closure(f: impl Fn(&[Value]) -> Value + Send + Sync + 'static) -> Self {
        Self::Closure(Arc::new(Closure::new(f)))
    }

    /// The option as a PHP value.
    pub fn to_value(&self) -> Value {
        match self {
            Self::Expression(expression) => expression.to_value(),
            Self::Closure(closure) => Value::Object(closure.clone()),
        }
    }
}

impl PartialEq for WhenExpression {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Expression(a), Self::Expression(b)) => a == b,
            (Self::Closure(a), Self::Closure(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl From<&str> for WhenExpression {
    fn from(source: &str) -> Self {
        Self::Expression(source.into())
    }
}

impl From<ExpressionSource> for WhenExpression {
    fn from(source: ExpressionSource) -> Self {
        Self::Expression(source)
    }
}

/// The named arguments of `new When(...)` besides `expression` and
/// `constraints`.
#[derive(Debug, Clone, Default)]
pub struct WhenOptions {
    pub values: Option<PhpArray>,
    pub otherwise: Vec<Nested>,
    pub common: Common,
}

/// `When`.
#[derive(Debug, Clone)]
pub struct When {
    pub base: ConstraintBase,
    pub expression: WhenExpression,
    pub constraints: Vec<ConstraintRef>,
    pub values: PhpArray,
    pub otherwise: Vec<ConstraintRef>,
}

impl PartialEq for When {
    fn eq(&self, other: &Self) -> bool {
        self.base == other.base
            && self.expression == other.expression
            && constraints_eq(&self.constraints, &other.constraints)
            && self.values == other.values
            && constraints_eq(&self.otherwise, &other.otherwise)
    }
}

impl When {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\When";

    /// `new When($expression, $constraints, ...)`: `constraints` is `None`
    /// for PHP's `null` (one constraint or an array of them otherwise).
    ///
    /// # Errors
    ///
    /// `MissingOptionsException` without constraints; what `Composite`
    /// refuses.
    pub fn new(
        expression: impl Into<WhenExpression>,
        constraints: Option<Vec<Nested>>,
        options: WhenOptions,
    ) -> Result<Self, Error> {
        let Some(constraints) = constraints else {
            return Err(Error::new(
                Class::MissingOptions(vec!["constraints".to_owned()]),
                format!(
                    "The options \"constraints\" must be set for constraint \"{}\".",
                    Self::CLASS
                ),
            ));
        };
        let base = ConstraintBase::new(options.common.groups, options.common.payload);
        let mut nested = composite::init(&base, Self::CLASS, vec![constraints, options.otherwise])?;
        let otherwise = nested.pop().unwrap_or_default();
        let constraints = nested.pop().unwrap_or_default();
        Ok(Self {
            base,
            expression: expression.into(),
            constraints,
            values: options.values.unwrap_or_default(),
            otherwise,
        })
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("expression", self.expression.to_value());
        properties.insert("constraints", composite::to_value(&self.constraints));
        properties.insert("values", Value::Array(self.values.clone()));
        properties.insert("otherwise", composite::to_value(&self.otherwise));
        properties
    }
}

impl ClassName for When {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(When, extends [composite::CLASS] {
    fn add_implicit_group_name(&self, group: &str) {
        composite::add_implicit_group_name(&self.base, &self.nested_constraints(), group);
    }

    fn nested_constraints(&self) -> Vec<ConstraintRef> {
        self.constraints
            .iter()
            .chain(&self.otherwise)
            .cloned()
            .collect()
    }

    fn is_composite(&self) -> bool {
        true
    }

    fn get_targets(&self) -> Targets {
        Targets::List(vec![Target::Class, Target::Property])
    }
});

/// `WhenValidator`.
#[derive(Debug, Clone, Default)]
pub struct WhenValidator {
    language: OnceLock<Arc<ExpressionLanguage>>,
}

impl WhenValidator {
    /// `new WhenValidator($expressionLanguage)`.
    pub fn with_language(language: Arc<ExpressionLanguage>) -> Self {
        Self {
            language: OnceLock::from(language),
        }
    }
}

impl ConstraintValidatorInterface for WhenValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<When>(constraint)?;

        let result = match &constraint.expression {
            WhenExpression::Closure(closure) => {
                let subject = context
                    .get_object()
                    .map_or(Value::Null, |object| Value::Object(object.clone()));
                closure
                    .downcast_ref::<Closure>()
                    .map_or(Ok(Value::Null), |closure| closure.call(&[subject]))?
            }
            WhenExpression::Expression(expression) => {
                let language = if let Some(language) = self.language.get() {
                    language
                } else {
                    let language = Arc::new(default_language()?);
                    self.language.get_or_init(|| language)
                };
                let mut variables = variables(&constraint.values, value, context);
                with_context_object(context, |context| {
                    variables.insert("context", context);
                    language
                        .evaluate(expression.input(), &variables)
                        .map_err(|error| expression_error(&error))
                })?
            }
        };

        let nested = if result.is_truthy() {
            &constraint.constraints
        } else if !constraint.otherwise.is_empty() {
            &constraint.otherwise
        } else {
            return Ok(());
        };
        let validator = context.get_validator();
        validator
            .in_context(context)
            .validate(value, Some(Constraints::List(nested.clone())), None)
    }
}
