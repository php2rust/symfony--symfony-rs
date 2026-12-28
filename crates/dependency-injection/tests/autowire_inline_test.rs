//! Tests/Attribute/AutowireInlineTest.php at symfony/dependency-injection
//! 7e8d8611. Names and assertions are PHPUnit's; data providers are
//! `#[case]`s. `createReflectionParameter()` is the constructor parameter
//! of an anonymous class: its declaring class is `class@anonymous` in the
//! test file.
//!
//! Upstream: symfony/dependency-injection Tests/Attribute/AutowireInlineTest.php

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_dependency_injection::Reference;
use php2rs_rustfony_dependency_injection::attribute::autowire_inline::{
    Arguments, build_definition, new,
};
use php2rs_rustfony_dependency_injection::attribute::property;
use php2rs_rustfony_dependency_injection::definition::Definition;
use rstest::rstest;

const FILE: &str = "Tests/Attribute/AutowireInlineTest.php";

fn list<const N: usize>(values: [Value; N]) -> Value {
    Value::Array(PhpArray::list(values))
}

fn r(id: &str) -> Value {
    Value::from(Reference::new(id))
}

fn index(value: &Value, key: &str) -> Value {
    value
        .as_array()
        .and_then(|a| a.get(&key.into()).cloned())
        .unwrap_or_default()
}

/// `$attribute->buildDefinition($attribute->value, null,
/// $this->createReflectionParameter())`.
fn build(attribute: &Value) -> Definition {
    build_definition(&property(attribute, "value"), None, "class@anonymous", FILE).unwrap()
}

#[test]
fn testInvalidFactoryArray() {
    let attribute = new(&Arguments {
        class: Some(list([Value::Int(123), Value::Int(456)])),
        ..Arguments::default()
    })
    .unwrap();
    assert!(
        list([Value::Int(123), Value::Int(456)])
            .identical(&index(&property(&attribute, "value"), "factory"))
    );
}

#[rstest]
#[case::missing_method(list([list([])]))]
#[case::invalid_method_value_type1(list([list([Value::Null])]))]
#[case::invalid_method_value_type2(list([list([Value::Int(123)])]))]
#[case::invalid_method_value_type3(list([list([Value::Bool(true)])]))]
#[case::invalid_method_value_type4(list([list([Value::Bool(false)])]))]
#[case::invalid_method_value_type5(list([list([Value::Object(std::sync::Arc::new(php2rs_compatibility_tools::value::object::GenericObject::new("stdClass", PhpArray::new())))])]))]
#[case::invalid_method_value_type6(list([list([list([])])]))]
#[case::invalid_arguments_value_type1(list([list([Value::from("someMethod"), Value::Null])]))]
#[case::invalid_arguments_value_type2(list([list([Value::from("someMethod"), Value::Int(123)])]))]
#[case::invalid_arguments_value_type3(list([list([Value::from("someMethod"), Value::Bool(true)])]))]
#[case::invalid_arguments_value_type4(list([list([Value::from("someMethod"), Value::Bool(false)])]))]
#[case::invalid_arguments_value_type5(list([list([Value::from("someMethod"), Value::Object(std::sync::Arc::new(php2rs_compatibility_tools::value::object::GenericObject::new("stdClass", PhpArray::new())))])]))]
#[case::invalid_arguments_value_type6(list([list([Value::from("someMethod"), Value::from("")])]))]
fn testInvalidCallsArray(#[case] calls: Value) {
    let attribute = new(&Arguments {
        class: Some(Value::from("someClass")),
        calls: calls.clone(),
        ..Arguments::default()
    })
    .unwrap();
    let value = property(&attribute, "value");
    assert!(Value::from("someClass").identical(&index(&value, "class")));
    assert!(calls.identical(&index(&value, "calls")));
}

#[test]
fn testClass() {
    let attribute = new(&Arguments {
        class: Some(Value::from("someClass")),
        ..Arguments::default()
    })
    .unwrap();
    let definition = build(&attribute);
    assert_eq!(Some("someClass".to_string()), definition.class());
    assert!(definition.arguments().is_empty());
    assert!(property(&attribute, "lazy").identical(&Value::Bool(false)));
}

#[test]
fn testClassAndParams() {
    let attribute = new(&Arguments {
        class: Some(Value::from("someClass")),
        arguments: list([Value::from("someParam")]),
        ..Arguments::default()
    })
    .unwrap();
    let definition = build(&attribute);
    assert_eq!(Some("someClass".to_string()), definition.class());
    assert!(list([Value::from("someParam")]).identical(&Value::Array(definition.arguments())));
    assert!(property(&attribute, "lazy").identical(&Value::Bool(false)));
}

#[test]
fn testClassAndParamsLazy() {
    let attribute = new(&Arguments {
        class: Some(Value::from("someClass")),
        arguments: list([Value::from("someParam")]),
        lazy: Value::Bool(true),
        ..Arguments::default()
    })
    .unwrap();
    let definition = build(&attribute);
    assert_eq!(Some("someClass".to_string()), definition.class());
    assert!(list([Value::from("someParam")]).identical(&Value::Array(definition.arguments())));
    assert!(property(&attribute, "lazy").identical(&Value::Bool(true)));
}

fn factory_cases(factory: &Value, expected: &Value, arguments: &Value, lazy: bool) {
    let attribute = new(&Arguments {
        class: Some(factory.clone()),
        arguments: arguments.clone(),
        lazy: Value::Bool(lazy),
        ..Arguments::default()
    })
    .unwrap();
    let definition = build(&attribute);
    assert_eq!(None, definition.class());
    assert!(
        phpunit_equals(expected, &definition.factory()),
        "{:?}",
        definition.factory()
    );
    assert!(arguments.identical(&Value::Array(definition.arguments())));
    assert!(property(&attribute, "lazy").identical(&Value::Bool(lazy)));
}

#[rstest]
#[case::string_callable(list([Value::Null, Value::from("someFunction")]), list([Value::Null, Value::from("someFunction")]))]
#[case::class_only(list([Value::from("someClass")]), list([Value::from("someClass"), Value::from("__invoke")]))]
#[case::reference_only(list([r("someClass")]), list([r("someClass"), Value::from("__invoke")]))]
#[case::class_with_method(list([Value::from("someClass"), Value::from("someStaticMethod")]), list([Value::from("someClass"), Value::from("someStaticMethod")]))]
#[case::reference_with_method(list([r("someClass"), Value::from("someMethod")]), list([r("someClass"), Value::from("someMethod")]))]
#[case::at_reference_with_method(list([Value::from("@someClass"), Value::from("someMethod")]), list([r("someClass"), Value::from("someMethod")]))]
fn testFactory(#[case] factory: Value, #[case] expected: Value) {
    factory_cases(&factory, &expected, &list([]), false);
}

#[rstest]
#[case::string_callable(list([Value::Null, Value::from("someFunction")]), list([Value::Null, Value::from("someFunction")]))]
#[case::class_only(list([Value::from("someClass")]), list([Value::from("someClass"), Value::from("__invoke")]))]
#[case::reference_only(list([r("someClass")]), list([r("someClass"), Value::from("__invoke")]))]
#[case::class_with_method(list([Value::from("someClass"), Value::from("someStaticMethod")]), list([Value::from("someClass"), Value::from("someStaticMethod")]))]
#[case::reference_with_method(list([r("someClass"), Value::from("someMethod")]), list([r("someClass"), Value::from("someMethod")]))]
#[case::at_reference_with_method(list([Value::from("@someClass"), Value::from("someMethod")]), list([r("someClass"), Value::from("someMethod")]))]
fn testFactoryAndParams(#[case] factory: Value, #[case] expected: Value) {
    factory_cases(
        &factory,
        &expected,
        &list([Value::from("someParam")]),
        false,
    );
}

#[rstest]
#[case::string_callable(list([Value::Null, Value::from("someFunction")]), list([Value::Null, Value::from("someFunction")]))]
#[case::class_only(list([Value::from("someClass")]), list([Value::from("someClass"), Value::from("__invoke")]))]
#[case::reference_only(list([r("someClass")]), list([r("someClass"), Value::from("__invoke")]))]
#[case::class_with_method(list([Value::from("someClass"), Value::from("someStaticMethod")]), list([Value::from("someClass"), Value::from("someStaticMethod")]))]
#[case::reference_with_method(list([r("someClass"), Value::from("someMethod")]), list([r("someClass"), Value::from("someMethod")]))]
#[case::at_reference_with_method(list([Value::from("@someClass"), Value::from("someMethod")]), list([r("someClass"), Value::from("someMethod")]))]
fn testFactoryAndParamsLazy(#[case] factory: Value, #[case] expected: Value) {
    factory_cases(&factory, &expected, &list([Value::from("someParam")]), true);
}

#[rstest]
#[case::method_with_empty_arguments(
    list([list([Value::from("someMethod"), list([])])]),
    list([list([Value::from("someMethod"), list([])])])
)]
#[case::method_with_arguments(
    list([list([Value::from("someMethod"), list([Value::from("someArgument")])])]),
    list([list([Value::from("someMethod"), list([Value::from("someArgument")])])])
)]
#[case::method_without_arguments_with_return_clone_true(
    list([list([Value::from("someMethod"), list([]), Value::Bool(true)])]),
    list([list([Value::from("someMethod"), list([]), Value::Bool(true)])])
)]
#[case::method_without_arguments_with_return_clone_false(
    list([list([Value::from("someMethod"), list([]), Value::Bool(false)])]),
    list([list([Value::from("someMethod"), list([])])])
)]
#[case::method_with_arguments_with_return_clone_true(
    list([list([Value::from("someMethod"), list([Value::from("someArgument")]), Value::Bool(true)])]),
    list([list([Value::from("someMethod"), list([Value::from("someArgument")]), Value::Bool(true)])])
)]
#[case::method_with_arguments_with_return_clone_false(
    list([list([Value::from("someMethod"), list([Value::from("someArgument")]), Value::Bool(false)])]),
    list([list([Value::from("someMethod"), list([Value::from("someArgument")])])])
)]
fn testCalls(#[case] calls: Value, #[case] expected: Value) {
    let attribute = new(&Arguments {
        class: Some(Value::from("someClass")),
        calls,
        ..Arguments::default()
    })
    .unwrap();
    let definition = build(&attribute);
    assert_eq!(Some("someClass".to_string()), definition.class());
    assert!(
        expected.identical(&Value::Array(definition.method_calls())),
        "{:?}",
        definition.method_calls()
    );
    assert!(definition.arguments().is_empty());
    assert!(property(&attribute, "lazy").identical(&Value::Bool(false)));
}
