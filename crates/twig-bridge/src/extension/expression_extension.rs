//! Port of Symfony\Bridge\Twig\Extension\ExpressionExtension.php: the
//! `expression()` function, which makes an `Expression`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/ExpressionExtension.php

pub mod definition;

use php2rs_compatibility_tools::value::Value;
use symfony_expression_language::expression::Expression;
use twig::extension::Extension;
use twig::extension::attribute::ClassMetadata;
use twig::interpreter::functions::NamedFunction;
use twig::runtime::{Call, R};
use twig::{TwigCallable, named_functions};

use self::definition::CREATE_EXPRESSION;
use super::attribute_declarations::{Declaration, class_metadata};
use crate::php;

/// `final class ExpressionExtension extends AbstractExtension`.
#[derive(Debug, Default)]
pub struct ExpressionExtension;

impl ExpressionExtension {
    /// `Symfony\Bridge\Twig\Extension\ExpressionExtension`.
    pub const CLASS: &str = definition::CLASS;

    /// The Rust functions of the callables
    /// ([`Extension::named_functions`]).
    #[must_use]
    pub fn rust_functions() -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_twig_bridge::extension::expression_extension",
            crate::extension::expression_extension,
            [expression]
        )
    }

    /// What the attributes of the class declare: `new
    /// AttributeExtension(ExpressionExtension::class)`.
    #[must_use]
    pub fn attributes() -> ClassMetadata {
        class_metadata(
            Self::CLASS,
            &definition::functions(),
            &[("createExpression", Declaration::Function("expression"))],
        )
    }

    /// `createExpression($expression)`: `new Expression($expression)`.
    pub fn create_expression(expression: &[u8]) -> Value {
        Expression::object(expression.to_vec())
    }
}

impl Extension for ExpressionExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        Self::rust_functions()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        definition::functions()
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
