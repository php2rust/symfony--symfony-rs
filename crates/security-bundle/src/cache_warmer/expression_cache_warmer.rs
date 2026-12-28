//! Port of Symfony\Bundle\SecurityBundle\CacheWarmer\ExpressionCacheWarmer.php:
//! parses the security expressions ahead, with the variable names the
//! `ExpressionVoter` gives, so that the voter finds them in the cache.
//!
//! The expression language is a [`ParseExpression`] (the security
//! `ExpressionLanguage`, or a test double).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle CacheWarmer/ExpressionCacheWarmer.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_expression_language::expression::Expression;
use symfony_expression_language::expression_language::ExpressionLanguage;
use symfony_expression_language::syntax_error::Error;

/// `$expressionLanguage->parse($expression, $names)`.
pub trait ParseExpression: Send + Sync {
    /// `parse($expression, $names)`.
    ///
    /// # Errors
    ///
    /// A syntax error.
    fn parse(&self, expression: &Expression, names: &[&str]) -> Result<(), Error>;
}

impl ParseExpression for ExpressionLanguage {
    fn parse(&self, expression: &Expression, names: &[&str]) -> Result<(), Error> {
        let names = PhpArray::list(names.iter().map(|&name| Value::from(name)));
        Self::parse(self, expression, &names, 0).map(|_| ())
    }
}

/// The names of the variables `ExpressionVoter` gives.
const NAMES: [&str; 8] = [
    "token",
    "user",
    "object",
    "subject",
    "role_names",
    "auth_checker",
    "request",
    "trust_resolver",
];

/// `final class ExpressionCacheWarmer implements CacheWarmerInterface`.
/// Deprecated since Symfony 8.2: the expressions of `access_control` rules are
/// compiled when the cache is warmed up.
pub struct ExpressionCacheWarmer {
    expressions: Vec<Expression>,
    expression_language: Arc<dyn ParseExpression>,
}

impl ExpressionCacheWarmer {
    /// `new ExpressionCacheWarmer($expressions, $expressionLanguage)`: a
    /// string expression is given as `Expression::new($string)`.
    pub fn new(
        expressions: Vec<Expression>,
        expression_language: Arc<dyn ParseExpression>,
    ) -> Self {
        symfony_deprecation_contracts::trigger_deprecation(
            b"symfony/security-bundle",
            b"8.2",
            b"The \"Symfony\\Bundle\\SecurityBundle\\CacheWarmer\\ExpressionCacheWarmer\" class is deprecated, as the expressions of \"access_control\" rules are compiled when warming up the cache.",
        );
        Self {
            expressions,
            expression_language,
        }
    }

    /// `isOptional()`.
    pub const fn is_optional() -> bool {
        true
    }

    /// `warmUp($cacheDir, $buildDir)`: the classes to preload (none).
    ///
    /// # Errors
    ///
    /// A syntax error of an expression.
    pub fn warm_up(
        &self,
        _cache_dir: &str,
        _build_dir: Option<&str>,
    ) -> Result<Vec<String>, Error> {
        for expression in &self.expressions {
            self.expression_language.parse(expression, &NAMES)?;
        }

        Ok(Vec::new())
    }
}
