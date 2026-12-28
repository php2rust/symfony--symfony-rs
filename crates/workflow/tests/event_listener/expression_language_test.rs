//! Port of Tests/EventListener/ExpressionLanguageTest.php.
//!
//! PHP runs the compiled expression with `eval()`. Here the compiled PHP
//! code is compared: `is_valid()` compiles to a comparison in parentheses,
//! so an operator around it applies to its result.
//!
//! Upstream: symfony/workflow Tests/EventListener/ExpressionLanguageTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Thrown, Value, php_array};
use php2rs_rustfony_workflow::event_listener::expression_language::{
    self, GuardValidator, GuardValidatorObject,
};
use rstest::rstest;

use crate::fixtures::std_class;

/// A validator that finds this number of violations.
struct Validator(usize);

impl GuardValidator for Validator {
    fn violation_count(&self, _object: &Value, _groups: &Value) -> Result<usize, Thrown> {
        Ok(self.0)
    }
}

const COMPILED: &str = "(0 === count($validator->validate($subject, null, null)))";

/// `provideIsValidExpressions()`.
#[rstest]
#[case("is_valid(subject)", COMPILED.to_owned(), true, true)]
#[case("is_valid(subject)", COMPILED.to_owned(), false, false)]
#[case("not is_valid(subject)", format!("(!{COMPILED})"), true, false)]
#[case("not is_valid(subject)", format!("(!{COMPILED})"), false, true)]
#[case("is_valid(subject) == true", format!("({COMPILED} == true)"), true, true)]
#[case("is_valid(subject) == true", format!("({COMPILED} == true)"), false, false)]
fn testCompiledIsValidDecidesLikeEvaluated(
    #[case] expression: &str,
    #[case] compiled: String,
    #[case] valid: bool,
    #[case] expected: bool,
) {
    let validator = Arc::new(Validator(usize::from(!valid)));
    let variables = php_array![
        "subject" => Value::Object(std_class()),
        "validator" => GuardValidatorObject::value(validator),
    ];

    let expression_language = expression_language::new().unwrap();
    assert_eq!(
        Value::Bool(expected),
        expression_language
            .evaluate(expression, &variables)
            .unwrap()
    );

    assert_eq!(
        compiled,
        expression_language
            .compile(expression, &php_array!["subject", "validator"])
            .unwrap()
            .to_string_lossy()
    );
}
