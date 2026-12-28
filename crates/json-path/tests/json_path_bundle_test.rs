//! Port of JsonPathBundleTest.php.
//!
//! Upstream: symfony/json-path Tests/JsonPathBundleTest.php

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_json_path::bundle::json_path_pass::case_value;
use php2rs_rustfony_json_path::bundle::services::{
    self, JSON_PATH_CRAWLER, JSON_PATH_CRAWLER_INTERFACE,
};
use php2rs_rustfony_json_path::bundle::{AS_JSON_PATH_FUNCTION, JsonPathBundle};
use php2rs_rustfony_json_path::{
    FunctionReturnType, JsonCrawlerInterface as _, JsonPathCrawler, JsonPathCrawlerInterface as _,
};
use symfony_bundle_test::{TestKernel, assert_instance_of, get, load, registry};
use symfony_dependency_injection::argument::ServiceLocatorArgument;
use symfony_dependency_injection::bundle_support::service::Service;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_dependency_injection::{Alias, ContainerBuilder};

const UPPERCASE: &str = "Symfony\\Component\\JsonPath\\Tests\\JsonPathBundleTestUppercase";
const HAS_TITLE: &str = "Symfony\\Component\\JsonPath\\Tests\\JsonPathBundleTestHasTitle";
const NOT_INVOKABLE: &str = "Symfony\\Component\\JsonPath\\Tests\\JsonPathBundleTestNotInvokable";

/// The three fixture classes: `#[AsJsonPathFunction(...)]` and
/// `__invoke(mixed $value)`.
fn register_fixtures(registry: &mut ClassRegistry) {
    services::register_classes(registry);
    let function = |class: &str, arguments: PhpArray| {
        let mut class = ClassMetadata::class(class);
        class.attributes.push(AttributeMetadata {
            class: AS_JSON_PATH_FUNCTION.to_owned(),
            arguments,
        });
        class
    };
    let invoke = || {
        MethodMetadata::public("__invoke")
            .with_parameters(vec![ParameterMetadata::new("value", Some("mixed"))])
    };
    registry.add_class(
        function(UPPERCASE, php_array!["upper"])
            .with_method(invoke())
            .with_constructor(|_| {
                Ok(Service::new(UPPERCASE, ())
                    .with_methods(&["__invoke"], |(), _, arguments| {
                        Some(Ok(match arguments.first() {
                            Some(Value::String(text)) => {
                                Value::string(text.as_bytes().to_ascii_uppercase())
                            }
                            _ => Value::Null,
                        }))
                    })
                    .into_value())
            }),
    );
    registry.add_class(
        function(
            HAS_TITLE,
            php_array!["has_title", case_value(FunctionReturnType::Logical)],
        )
        .with_method(invoke())
        .with_constructor(|_| {
            Ok(Service::new(HAS_TITLE, ())
                .with_methods(&["__invoke"], |(), _, arguments| {
                    Some(Ok(Value::Bool(matches!(
                        arguments.first(),
                        Some(Value::String(text)) if !text.as_bytes().is_empty()
                    ))))
                })
                .into_value())
        }),
    );
    registry.add_class(function(NOT_INVOKABLE, php_array!["broken"]));
}

/// `new JsonPathBundleTestKernel(...)`.
fn kernel() -> TestKernel {
    TestKernel::new(
        "Symfony\\Component\\JsonPath\\Tests\\JsonPathBundleTestKernel",
        &registry(register_fixtures),
        || [Arc::new(JsonPathBundle::bundle()) as _],
    )
    .with_build(|container| {
        for class in [UPPERCASE, HAS_TITLE] {
            container
                .register(class, Some(class))?
                .set_autoconfigured(true);
        }
        container.set_alias(
            "test.json_path.crawler",
            Alias::new("json_path.crawler", true),
        )?;
        container.set_alias(
            "test.json_path.crawler_interface",
            Alias::new(JSON_PATH_CRAWLER_INTERFACE, true),
        )?;
        Ok(())
    })
}

/// `$kernel->getContainer()->get('test.json_path.crawler')->crawl($json)->find($query)`.
fn find(json: &str, query: &str) -> php2rs_rustfony_json_path::Result<Vec<Value>> {
    let kernel = kernel().boot();
    let crawler = get(&kernel, "test.json_path.crawler");
    Service::<JsonPathCrawler>::of(&crawler)
        .unwrap()
        .crawl(json)
        .find(query)
}

#[test]
fn testCrawlerIsWiredToTaggedFunctions() {
    let bundle = JsonPathBundle::bundle();
    let mut container = ContainerBuilder::new();
    bundle.build(&mut container).unwrap();
    let container = load(&bundle, &[Value::Array(PhpArray::new())], container).unwrap();

    assert!(container.has_definition("json_path.crawler"));
    assert_eq!(
        "json_path.crawler",
        container
            .get_alias(JSON_PATH_CRAWLER_INTERFACE)
            .unwrap()
            .to_string()
    );

    let argument = container
        .get_definition("json_path.crawler")
        .unwrap()
        .argument(0)
        .unwrap();
    let locator = ServiceLocatorArgument::from_value(&argument).unwrap();
    let tagged = locator.tagged_iterator_argument().unwrap();
    assert_eq!(Some("json_path.function"), tagged.tag().as_deref());
    assert_eq!(Some("name"), tagged.index_attribute().as_deref());
}

#[test]
fn testCrawlerIsRegistered() {
    let kernel = kernel().boot();

    assert_instance_of(JSON_PATH_CRAWLER, &get(&kernel, "test.json_path.crawler"));
}

#[test]
fn testCrawlerInterfaceIsAliased() {
    let kernel = kernel().boot();

    assert_instance_of(
        JSON_PATH_CRAWLER_INTERFACE,
        &get(&kernel, "test.json_path.crawler_interface"),
    );
}

#[test]
fn testFunctionAttributeIsAutoconfigured() {
    let result = find(
        r#"{"items": [{"title": "hello"}, {"title": "world"}]}"#,
        r#"$.items[?upper(@.title) == "HELLO"]"#,
    );

    assert_eq!(
        vec![Value::Array(php_array!["title" => "hello"])],
        result.unwrap()
    );
}

#[test]
fn testFunctionArityIsCollected() {
    let e = find(
        r#"{"items": [{"title": "hello"}]}"#,
        r#"$.items[?upper(@.title, @.title) == "HELLO"]"#,
    )
    .unwrap_err();

    assert!(
        e.message()
            .contains(r#"the JsonPath function "upper" requires exactly 1 argument(s)"#),
        "{}",
        e.message()
    );
}

#[test]
fn testFunctionReturnTypeIsCollected() {
    let e = find(
        r#"{"items": [{"title": "hello"}]}"#,
        "$.items[?has_title(@.title) == true]",
    )
    .unwrap_err();

    assert!(
        e.message().contains(
            r#"the result of the custom JsonPath function "has_title" (LogicalType) cannot be used in comparisons"#
        ),
        "{}",
        e.message()
    );
}

#[test]
fn testNotInvokableFunctionIsRejected() {
    let e = TestKernel::new(
        "Symfony\\Component\\JsonPath\\Tests\\InvalidJsonPathBundleTestKernel",
        &registry(register_fixtures),
        || [Arc::new(JsonPathBundle::bundle()) as _],
    )
    .with_build(|container| {
        container
            .register(NOT_INVOKABLE, Some(NOT_INVOKABLE))?
            .set_autoconfigured(true);
        Ok(())
    })
    .try_boot()
    .err()
    .unwrap();

    assert_eq!(
        "Symfony\\Component\\DependencyInjection\\Exception\\LogicException",
        e.class()
    );
    assert!(
        e.message().contains(&format!(
            "The \"{AS_JSON_PATH_FUNCTION}\" attribute can only be applied to invokable classes, \"{NOT_INVOKABLE}\" is not invokable."
        )),
        "{}",
        e.message()
    );
}
