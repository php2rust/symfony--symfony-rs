//! Port of Symfony\Bridge\Twig\Extension\ExpressionExtension.php: the
//! `expression()` function, which makes an `Expression`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/ExpressionExtension.php

use php_value::Value;
use symfony_expression_language::expression::Expression;
use twig::TwigCallable;
use twig::extension::Extension;
use twig::runtime::{Call, R};
use twig::util::callable_arguments::Parameter;

use crate::php;

/// `final class ExpressionExtension extends AbstractExtension`.
#[derive(Debug, Default)]
pub struct ExpressionExtension;

const CREATE_EXPRESSION: &str =
    "Symfony\\Bridge\\Twig\\Extension\\ExpressionExtension::createExpression";

impl ExpressionExtension {
    /// `Symfony\Bridge\Twig\Extension\ExpressionExtension`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\ExpressionExtension";

    /// `createExpression($expression)`: `new Expression($expression)`.
    pub fn create_expression(expression: &[u8]) -> Value {
        Expression::object(expression.to_vec())
    }
}

impl Extension for ExpressionExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn functions(&self) -> Vec<TwigCallable> {
        vec![
            TwigCallable::function("expression", Some(CREATE_EXPRESSION)).rust(
                "::symfony_twig_bridge::extension::expression_extension::expression",
                vec![Parameter::required("expression")],
            ),
        ]
    }
}

/// The `expression(expression)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn expression(_call: &Call<'_>, arguments: Vec<Value>) -> R {
    let expression = php::string(
        arguments.first().unwrap_or(&Value::Null),
        CREATE_EXPRESSION,
        1,
        "expression",
    )?;
    Ok(ExpressionExtension::create_expression(
        expression.as_bytes(),
    ))
}
