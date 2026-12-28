//! Port of WhenWithoutExpressionLanguageTest.php.
//! `testStringExpressionRequiresExpressionLanguage` is n/a: this port
//! always has symfony-expression-language.
//!
//! Upstream: symfony/validator Tests/Constraints/WhenWithoutExpressionLanguageTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::object::Closure;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::composite::list;
use php2rs_rustfony_validator::constraints::not_null::NotNull;
use php2rs_rustfony_validator::constraints::when::{When, WhenExpression, WhenOptions};
use php2rs_rustfony_validator::exception::Error;

#[test]
fn testClosureDoesNotRequireExpressionLanguage() -> Result<(), Error> {
    let when = When::new(
        WhenExpression::closure(|_| Value::Bool(true)),
        Some(list([Arc::new(NotNull::new(None, Common::default()))
            as php2rs_rustfony_validator::ConstraintRef])),
        WhenOptions::default(),
    )?;
    assert!(matches!(
        when.expression,
        WhenExpression::Closure(ref closure) if closure.downcast_ref::<Closure>().is_some()
    ));
    Ok(())
}
