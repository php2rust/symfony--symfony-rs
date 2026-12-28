//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\ExpressionLanguageTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the
//! `TestServiceContainer` test case (`functional_app`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/ExpressionLanguageTest.php
#![allow(non_snake_case)]

use php2rs_compatibility_tools::value::{Value, php_array};
use symfony_dependency_injection::service_object::call_method;
use symfony_expression_language::application_constants;

use super::functional_app::with_test_case;
use super::functional_client::{boot, service};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\ExpressionLanguageTest";

/// `\PHP_VERSION` of the PHP that this port follows.
const PHP_VERSION: &str = "8.4.27";

#[rstest::rstest]
#[case::controller("controller.expression_language")]
#[case::validator("validator.expression_language")]
fn testConstantFunctionAllowsAnyConstant(#[case] id: &str) {
    application_constants::define(|constants| {
        constants.define("PHP_VERSION", Value::from(PHP_VERSION));
    });
    with_test_case(CLASS, id, |case| {
        boot(case, &php_array!["test_case" => "TestServiceContainer"]);

        let result = call_method(
            &service(case, id),
            "evaluate",
            &[Value::from("constant(\"PHP_VERSION\")")],
        )
        .expect("evaluate");
        assert_eq!(Value::from(PHP_VERSION), result);
    });
}
