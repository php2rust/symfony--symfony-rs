//! Port of WhenWithoutExpressionLanguageTest.php.
//! `testStringExpressionRequiresExpressionLanguage` is n/a: this port
//! always has symfony-expression-language.
//!
//! Upstream: symfony/validator Tests/Constraints/WhenWithoutExpressionLanguageTest.php

use std::sync::Arc;

use php_value::Value;
use php_value::object::Closure;
use symfony_validator::constraints::Common;
use symfony_validator::constraints::composite::list;
use symfony_validator::constraints::not_null::NotNull;
use symfony_validator::constraints::when::{When, WhenExpression, WhenOptions};
use symfony_validator::exception::Error;

#[test]
fn testClosureDoesNotRequireExpressionLanguage() -> Result<(), Error> {
    let when = When::new(
        WhenExpression::closure(|_| Value::Bool(true)),
        Some(list([
            Arc::new(NotNull::new(None, Common::default())) as symfony_validator::ConstraintRef
        ])),
        WhenOptions::default(),
    )?;
    assert!(matches!(
        when.expression,
        WhenExpression::Closure(ref closure) if closure.downcast_ref::<Closure>().is_some()
    ));
    Ok(())
}
