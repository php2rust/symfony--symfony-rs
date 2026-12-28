//! Port of ExpressionConfigurator.php: `expr('...')`, an `Expression`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Loader/Configurator/ExpressionConfigurator.php

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::dumper::EXPRESSION;
use crate::object::object_value;

/// `ExpressionConfigurator extends Expression`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpressionConfigurator {
    expression: String,
}

impl ExpressionConfigurator {
    pub const CLASS: &'static str =
        "Symfony\\Component\\DependencyInjection\\Loader\\Configurator\\ExpressionConfigurator";

    /// `new ExpressionConfigurator($expression)`.
    pub fn new(expression: &str) -> Self {
        Self {
            expression: expression.to_string(),
        }
    }

    /// `(string) $expression`.
    pub fn expression(&self) -> &str {
        &self.expression
    }
}

impl PhpObject for ExpressionConfigurator {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("expression", Value::from(self.expression.as_str()));
        properties
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.expression.as_str()))
    }

    fn instance_of(&self, class: &str) -> bool {
        class == EXPRESSION
    }
}

impl From<ExpressionConfigurator> for Value {
    fn from(expression: ExpressionConfigurator) -> Self {
        object_value(expression)
    }
}
