//! Port of Symfony\Component\ExpressionLanguage\Expression.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/expression-language Expression.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Value};

use crate::parsed_expression::ParsedExpression;

/// An expression's source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expression {
    expression: PhpString,
}

impl Expression {
    pub fn new(expression: impl Into<PhpString>) -> Self {
        Self {
            expression: expression.into(),
        }
    }

    /// `(string) $expression`.
    pub fn as_php_string(&self) -> &PhpString {
        &self.expression
    }
}

impl Expression {
    /// `Symfony\Component\ExpressionLanguage\Expression`.
    pub const CLASS: &'static str = "Symfony\\Component\\ExpressionLanguage\\Expression";

    /// `new Expression($expression)` as a PHP value.
    pub fn object(expression: impl Into<PhpString>) -> Value {
        Value::new_object(Self::new(expression))
    }

    /// The expression a value holds, if it is an `Expression`.
    pub fn of(value: &Value) -> Option<&Self> {
        match value {
            Value::Object(object) => object.downcast_ref::<Self>(),
            _ => None,
        }
    }
}

impl PhpObject for Expression {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("expression", Value::String(self.expression.clone()));
        properties
    }

    /// `__toString()`: the expression.
    fn to_php_string(&self) -> Option<PhpString> {
        Some(self.expression.clone())
    }
}

impl fmt::Display for Expression {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.expression.to_string_lossy())
    }
}

/// What `ExpressionLanguage`'s methods take (`Expression|string`): a
/// source, an `Expression`, or a `ParsedExpression`, which is not parsed
/// again.
#[derive(Debug, Clone)]
pub enum ExpressionInput {
    Source(PhpString),
    Parsed(Arc<ParsedExpression>),
}

impl ExpressionInput {
    /// `(string) $expression`.
    pub fn source(&self) -> &PhpString {
        match self {
            Self::Source(s) => s,
            Self::Parsed(p) => p.expression().as_php_string(),
        }
    }
}

impl From<&str> for ExpressionInput {
    fn from(s: &str) -> Self {
        Self::Source(PhpString::from(s))
    }
}

impl From<String> for ExpressionInput {
    fn from(s: String) -> Self {
        Self::Source(PhpString::from(s))
    }
}

impl From<&[u8]> for ExpressionInput {
    fn from(s: &[u8]) -> Self {
        Self::Source(PhpString::from(s))
    }
}

impl From<PhpString> for ExpressionInput {
    fn from(s: PhpString) -> Self {
        Self::Source(s)
    }
}

impl From<&Expression> for ExpressionInput {
    fn from(e: &Expression) -> Self {
        Self::Source(e.expression.clone())
    }
}

impl From<Expression> for ExpressionInput {
    fn from(e: Expression) -> Self {
        Self::Source(e.expression)
    }
}

impl From<Arc<ParsedExpression>> for ExpressionInput {
    fn from(p: Arc<ParsedExpression>) -> Self {
        Self::Parsed(p)
    }
}

impl From<&Arc<ParsedExpression>> for ExpressionInput {
    fn from(p: &Arc<ParsedExpression>) -> Self {
        Self::Parsed(Arc::clone(p))
    }
}
