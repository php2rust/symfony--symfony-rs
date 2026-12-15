//! Port of Symfony\Component\Security\Core\Authorization\ExpressionLanguage
//! and `ExpressionLanguageProvider`: the base `ExpressionLanguage` with the
//! functions `is_authenticated()`, `is_fully_authenticated()`,
//! `is_granted()` and `is_remember_me()`.
//!
//! The security `ExpressionLanguage` is the base class with one more
//! provider: [`expression_language`] makes it. As a PHP value (a service)
//! it is an [`ExpressionLanguageObject`], which holds what evaluates the
//! expressions ([`Evaluate`], which a test can mock).
//!
//! Upstream: symfony/security-core Authorization/ExpressionLanguage.php Authorization/ExpressionLanguageProvider.php

use std::sync::Arc;

use php_value::{PhpArray, PhpString, Thrown, Value};
use symfony_expression_language::expression::Expression;
use symfony_expression_language::expression_function::{
    ExpressionFunction, ExpressionFunctionProvider,
};
use symfony_expression_language::expression_language::{
    CacheItemPool, ExpressionLanguage as BaseExpressionLanguage,
};
use symfony_expression_language::syntax_error::Error;

use super::authorization_checker::authorization_checker_of;

/// `Symfony\Component\Security\Core\Authorization\ExpressionLanguage`.
pub const EXPRESSION_LANGUAGE: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\ExpressionLanguage";

/// `Symfony\Component\ExpressionLanguage\ExpressionLanguage`, its parent.
const BASE_EXPRESSION_LANGUAGE: &str = "Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage";

/// `class ExpressionLanguageProvider implements
/// ExpressionFunctionProviderInterface`.
#[derive(Debug, Default, Clone, Copy)]
pub struct ExpressionLanguageProvider;

/// `$variables['auth_checker']->isGranted($attribute, $subject)`.
fn is_granted(variables: &PhpArray, attribute: &Value, subject: &Value) -> Result<Value, Error> {
    let checker = variables
        .get(&"auth_checker".into())
        .cloned()
        .unwrap_or_default();
    let Some(checker) = authorization_checker_of(&checker) else {
        return Err(Thrown::new(
            "Error",
            format!(
                "Call to a member function isGranted() on {}",
                checker.debug_type()
            ),
            0,
        )
        .into());
    };
    checker
        .is_granted(attribute, subject, None)
        .map(Value::Bool)
        .map_err(|e| Error::from(e.to_thrown()))
}

/// `$variables['token'] && ...`: whether the token variable is truthy.
fn has_token(variables: &PhpArray) -> bool {
    variables.get(&"token".into()).is_some_and(Value::is_truthy)
}

impl ExpressionFunctionProvider for ExpressionLanguageProvider {
    /// `getFunctions()`.
    fn functions(&self) -> Result<Vec<ExpressionFunction>, Error> {
        Ok(vec![
            ExpressionFunction::new(
                "is_authenticated",
                |_| {
                    Ok(PhpString::from(
                        "$auth_checker->isGranted(\"IS_AUTHENTICATED\")",
                    ))
                },
                |variables, _| {
                    is_granted(variables, &Value::from("IS_AUTHENTICATED"), &Value::Null)
                },
            ),
            ExpressionFunction::new(
                "is_fully_authenticated",
                |_| {
                    Ok(PhpString::from(
                        "$token && $auth_checker->isGranted(\"IS_AUTHENTICATED_FULLY\")",
                    ))
                },
                |variables, _| {
                    if !has_token(variables) {
                        return Ok(Value::Bool(false));
                    }
                    is_granted(
                        variables,
                        &Value::from("IS_AUTHENTICATED_FULLY"),
                        &Value::Null,
                    )
                },
            ),
            ExpressionFunction::new(
                "is_granted",
                |arguments| {
                    let attributes = arguments.first().cloned().unwrap_or_default();
                    let object = arguments
                        .get(1)
                        .cloned()
                        .unwrap_or_else(|| PhpString::from("null"));
                    let mut source = b"$auth_checker->isGranted(".to_vec();
                    source.extend_from_slice(attributes.as_bytes());
                    source.extend_from_slice(b", ");
                    source.extend_from_slice(object.as_bytes());
                    source.push(b')');
                    Ok(PhpString::from(source))
                },
                |variables, arguments| {
                    let attributes = arguments.first().cloned().unwrap_or_default();
                    let object = arguments.get(1).cloned().unwrap_or_default();
                    is_granted(variables, &attributes, &object)
                },
            ),
            ExpressionFunction::new(
                "is_remember_me",
                |_| {
                    Ok(PhpString::from(
                        "$token && $auth_checker->isGranted(\"IS_REMEMBERED\")",
                    ))
                },
                |variables, _| {
                    if !has_token(variables) {
                        return Ok(Value::Bool(false));
                    }
                    is_granted(variables, &Value::from("IS_REMEMBERED"), &Value::Null)
                },
            ),
        ])
    }
}

/// `new ExpressionLanguage($cache, $providers)`: the base class with the
/// security functions first (`array_unshift`), so that `providers` can
/// override them.
///
/// # Errors
///
/// What registering a provider throws.
pub fn expression_language(
    cache: Option<Arc<dyn CacheItemPool>>,
    providers: &[&dyn ExpressionFunctionProvider],
) -> Result<BaseExpressionLanguage, Error> {
    let mut all: Vec<&dyn ExpressionFunctionProvider> = vec![&ExpressionLanguageProvider];
    all.extend_from_slice(providers);
    BaseExpressionLanguage::with(cache, &all)
}

/// `$expressionLanguage->evaluate($expression, $values)`, what
/// `ExpressionVoter` calls.
pub trait Evaluate: Send + Sync {
    /// `evaluate($expression, $values)`.
    ///
    /// # Errors
    ///
    /// What the expression throws, or a syntax error.
    fn evaluate(&self, expression: &Expression, values: &PhpArray) -> Result<Value, Error>;

    /// `parse($expression, $names)` (what `ExpressionCacheWarmer`
    /// calls); a language that only evaluates (a test double) parses
    /// nothing.
    ///
    /// # Errors
    ///
    /// A syntax error.
    fn parse(&self, _expression: &Expression, _names: &PhpArray) -> Result<(), Error> {
        Ok(())
    }
}

impl Evaluate for BaseExpressionLanguage {
    fn evaluate(&self, expression: &Expression, values: &PhpArray) -> Result<Value, Error> {
        Self::evaluate(self, expression, values)
    }

    fn parse(&self, expression: &Expression, names: &PhpArray) -> Result<(), Error> {
        Self::parse(self, expression, names, 0).map(|_| ())
    }
}

/// A security `ExpressionLanguage` as a PHP value (a service).
pub struct ExpressionLanguageObject(Arc<dyn Evaluate>);

impl std::fmt::Debug for ExpressionLanguageObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ExpressionLanguageObject")
    }
}

impl ExpressionLanguageObject {
    /// `language` as a PHP value.
    pub fn value(language: Arc<dyn Evaluate>) -> Value {
        Value::new_object(Self(language))
    }

    /// What evaluates the expressions, when `value` is an
    /// `ExpressionLanguageObject`.
    pub fn of(value: &Value) -> Option<Arc<dyn Evaluate>> {
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<Self>())
            .map(|object| Arc::clone(&object.0))
    }
}

impl php_value::PhpObject for ExpressionLanguageObject {
    fn class(&self) -> &'static str {
        EXPRESSION_LANGUAGE
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(EXPRESSION_LANGUAGE)
            || class.eq_ignore_ascii_case(BASE_EXPRESSION_LANGUAGE)
    }
}
