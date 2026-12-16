//! What the compiler sees of `ExpressionExtension`: its class and the
//! `expression()` function. `build.rs` compiles templates with it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/ExpressionExtension.php

use twig::TwigCallable;
use twig::util::callable_arguments::Parameter;

/// `Symfony\Bridge\Twig\Extension\ExpressionExtension`.
pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\ExpressionExtension";

/// The PHP callable of the `expression()` function.
pub const CREATE_EXPRESSION: &str =
    "Symfony\\Bridge\\Twig\\Extension\\ExpressionExtension::createExpression";

/// `getFunctions()`.
#[must_use]
pub fn functions() -> Vec<TwigCallable> {
    vec![
        TwigCallable::function("expression", Some(CREATE_EXPRESSION)).rust(
            "::symfony_twig_bridge::extension::expression_extension::expression",
            vec![Parameter::required("expression")],
        ),
    ]
}
