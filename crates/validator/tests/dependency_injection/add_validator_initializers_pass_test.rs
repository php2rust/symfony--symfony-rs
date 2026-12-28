//! Port of Symfony\Component\Validator\Tests\DependencyInjection\AddValidatorInitializersPassTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Tests/DependencyInjection/AddValidatorInitializersPassTest.php

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_validator::dependency_injection::AddValidatorInitializersPass;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference};

#[test]
fn testProcess() {
    let mut container = ContainerBuilder::new();
    container
        .register("initializer1", None)
        .expect("register")
        .add_tag("validator.initializer", PhpArray::new());
    container
        .register("initializer2", None)
        .expect("register")
        .add_tag("validator.initializer", PhpArray::new());
    container
        .register("validator.builder", None)
        .expect("register")
        .add_argument(Value::Array(PhpArray::new()));

    AddValidatorInitializersPass::new()
        .process(&mut container)
        .expect("process");

    let expected = PhpArray::list([Value::Array(PhpArray::list([
        Value::from("addObjectInitializers"),
        Value::Array(php_array![PhpArray::list([
            Value::from(Reference::new("initializer1")),
            Value::from(Reference::new("initializer2")),
        ])]),
    ]))]);
    let actual = container
        .get_definition("validator.builder")
        .expect("validator.builder")
        .method_calls();
    assert!(
        loose_equals(&Value::Array(expected), &Value::Array(actual.clone())),
        "{actual:?}"
    );
}
