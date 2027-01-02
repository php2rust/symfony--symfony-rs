//! Tests/ExpressionLanguageTest.php at symfony/dependency-injection
//! v8.2.3. `StringBackedEnum` is an enum of the constants registry.
//!
//! Upstream: symfony/dependency-injection Tests/ExpressionLanguageTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_dependency_injection::expression_language;

const STRING_BACKED_ENUM: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\StringBackedEnum";

#[test]
fn testConstantAndEnumFunctionsAllowAnyConstant() {
    let mut constants = Registry::with_core();
    constants.define("PHP_VERSION", Value::from("8.4.27"));
    constants.define_enum(
        STRING_BACKED_ENUM,
        vec![EnumCase::new(
            STRING_BACKED_ENUM,
            "Bar",
            Some(Value::from("bar")),
        )],
    );
    let php_version = constants.constant("PHP_VERSION").unwrap().clone();
    let expression_language =
        expression_language::with_constants(None, &[], None, None, Arc::new(constants)).unwrap();

    let evaluated = expression_language
        .evaluate("constant(\"PHP_VERSION\")", &php_array![])
        .unwrap();
    assert!(php_version.identical(&evaluated), "{evaluated:?}");

    let name = format!("{STRING_BACKED_ENUM}::Bar");
    let evaluated = expression_language
        .evaluate("enum(name)", &php_array!["name" => name])
        .unwrap();
    let case = evaluated
        .as_object()
        .and_then(|object| object.downcast_ref::<EnumCase>())
        .unwrap();
    assert_eq!(STRING_BACKED_ENUM, evaluated.as_object().unwrap().class());
    assert_eq!("Bar", case.name());
}
