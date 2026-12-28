//! Port of Symfony\Component\ExpressionLanguage\Node\ConditionalNode.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/expression-language Node/ConditionalNode.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::Node;
use crate::compiler::Compiler;
use crate::expression_function::Functions;
use crate::syntax_error::Error;

/// `expr1 ? expr2 : expr3`, or `expr1 ?: expr3`, for which upstream's
/// `expr1` and `expr2` are the same node.
#[derive(Debug, Clone, PartialEq)]
pub struct ConditionalNode {
    pub expr1: Box<Node>,
    /// `None` for `expr1 ?: expr3`.
    pub expr2: Option<Box<Node>>,
    pub expr3: Box<Node>,
}

impl ConditionalNode {
    pub fn new(expr1: impl Into<Node>, expr2: impl Into<Node>, expr3: impl Into<Node>) -> Self {
        Self {
            expr1: Box::new(expr1.into()),
            expr2: Some(Box::new(expr2.into())),
            expr3: Box::new(expr3.into()),
        }
    }

    /// `new ConditionalNode($expr1, $expr1, $expr3)`.
    pub fn short(expr1: impl Into<Node>, expr3: impl Into<Node>) -> Self {
        Self {
            expr1: Box::new(expr1.into()),
            expr2: None,
            expr3: Box::new(expr3.into()),
        }
    }

    pub(crate) fn compile(&self, compiler: &mut Compiler) -> Result<(), Error> {
        compiler.raw("((").compile(&self.expr1)?;
        match &self.expr2 {
            Some(expr2) => compiler.raw(") ? (").compile(expr2)?.raw(") : ("),
            None => compiler.raw(") ?: ("),
        };
        compiler.compile(&self.expr3)?.raw("))");
        Ok(())
    }

    pub(crate) fn evaluate(
        &self,
        functions: &Functions,
        values: &PhpArray,
    ) -> Result<Value, Error> {
        let value = self.expr1.evaluate(functions, values)?;
        if value.is_truthy() {
            return match &self.expr2 {
                Some(expr2) => expr2.evaluate(functions, values),
                None => Ok(value),
            };
        }
        self.expr3.evaluate(functions, values)
    }
}
