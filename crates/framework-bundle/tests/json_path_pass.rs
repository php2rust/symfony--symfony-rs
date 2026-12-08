//! Port of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\Compiler\JsonPathPassTest.php.
//!
//! symfony/json-path is not ported: the class registry declares
//! `FunctionReturnType`'s cases, as the recorded kernel's registry does.
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/Compiler/JsonPathPassTest.php

use std::sync::Arc;

use php_value::object::EnumCase;
use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::class_metadata::{ClassKind, ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, ErrorKind};
use symfony_framework_bundle::dependency_injection::compiler::JsonPathPass;

const FUNCTION_RETURN_TYPE: &str = "Symfony\\Component\\JsonPath\\FunctionReturnType";
const JSON_PATH_CRAWLER: &str = "Symfony\\Component\\JsonPath\\JsonPathCrawler";

/// `enum FunctionReturnType: string { case Value = 'value'; case Logical
/// = 'logical'; case Nodes = 'nodes'; }`.
fn cases() -> Vec<EnumCase> {
    EnumCase::declare(
        FUNCTION_RETURN_TYPE,
        &[
            ("Value".to_owned(), Some(Value::from("value"))),
            ("Logical".to_owned(), Some(Value::from("logical"))),
            ("Nodes".to_owned(), Some(Value::from("nodes"))),
        ],
    )
}

fn case(name: &str) -> Value {
    let case = cases()
        .into_iter()
        .find(|c| c.name() == name)
        .expect("a case");
    Value::Object(case.object())
}

fn container() -> ContainerBuilder {
    let mut enum_ = ClassMetadata::class(FUNCTION_RETURN_TYPE);
    enum_.kind = ClassKind::Enum;
    enum_.constants = cases()
        .into_iter()
        .map(|c| (c.name().to_owned(), Value::Object(c.object())))
        .collect();
    let mut registry = ClassRegistry::new();
    registry.add_class(enum_);

    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
        .register("json_path.crawler", Some(JSON_PATH_CRAWLER))
        .unwrap()
        .set_arguments(PhpArray::list([Value::Null, Value::Array(PhpArray::new())]));
    container
}

/// The second argument of `json_path.crawler`, with the enum cases by name.
fn functions(container: &mut ContainerBuilder) -> Vec<(String, Value, Option<String>)> {
    let argument = container
        .get_definition("json_path.crawler")
        .unwrap()
        .argument(1)
        .unwrap();
    let Value::Array(functions) = argument else {
        panic!("an array");
    };
    functions
        .iter()
        .map(|(name, function)| {
            let Value::Array(function) = function else {
                panic!("an array");
            };
            let keys: Vec<String> = function
                .keys()
                .map(|k| String::from_utf8_lossy(&k.bytes()).into_owned())
                .collect();
            assert_eq!(keys, ["arity", "return_type"]);
            let return_type = match function.get(&"return_type".into()) {
                Some(Value::Null) => None,
                Some(Value::Object(o)) => {
                    let case = o.downcast_ref::<EnumCase>().expect("an enum case");
                    assert_eq!(o.class(), FUNCTION_RETURN_TYPE);
                    Some(case.name().to_owned())
                }
                other => panic!("unexpected return type {other:?}"),
            };
            (
                String::from_utf8_lossy(&name.bytes()).into_owned(),
                function.get(&"arity".into()).cloned().unwrap(),
                return_type,
            )
        })
        .collect()
}

#[test]
fn testReturnTypeIsReadBackFromTheTag() {
    let mut container = container();
    container.register("upper", None).unwrap().add_tag(
        "json_path.function",
        php_array!["name" => "upper", "return_type" => "logical", "arity" => 1],
    );

    JsonPathPass::new().process(&mut container).unwrap();

    assert_eq!(
        functions(&mut container),
        [(
            "upper".to_owned(),
            Value::Int(1),
            Some("Logical".to_owned())
        )]
    );
}

#[test]
fn testReturnTypeIsKeptWhenTheTagAlreadyHoldsAnEnum() {
    let mut container = container();
    container.register("upper", None).unwrap().add_tag(
        "json_path.function",
        php_array!["name" => "upper", "return_type" => case("Nodes"), "arity" => 1],
    );

    JsonPathPass::new().process(&mut container).unwrap();

    assert_eq!(
        functions(&mut container),
        [("upper".to_owned(), Value::Int(1), Some("Nodes".to_owned()))]
    );
}

#[test]
fn testReturnTypeDefaultsToNull() {
    let mut container = container();
    container.register("upper", None).unwrap().add_tag(
        "json_path.function",
        php_array!["name" => "upper", "arity" => 1],
    );

    JsonPathPass::new().process(&mut container).unwrap();

    assert_eq!(
        functions(&mut container),
        [("upper".to_owned(), Value::Int(1), None)]
    );
}

/// `FunctionReturnType::from()` of a value no case has: PHP's
/// `ValueError`.
#[test]
fn an_unknown_return_type_is_a_value_error() {
    let mut container = container();
    container.register("upper", None).unwrap().add_tag(
        "json_path.function",
        php_array!["name" => "upper", "return_type" => "number", "arity" => 1],
    );

    let error = JsonPathPass::new().process(&mut container).unwrap_err();

    assert_eq!(
        (error.kind(), error.message().as_str()),
        (
            &ErrorKind::Other("ValueError".to_owned()),
            "\"number\" is not a valid backing value for enum Symfony\\Component\\JsonPath\\FunctionReturnType"
        )
    );
}
