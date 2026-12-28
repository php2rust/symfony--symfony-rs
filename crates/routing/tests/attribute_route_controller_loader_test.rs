//! Port of Symfony\Component\Routing\Tests\Loader\AttributeRouteControllerLoaderTest.php.
//! The fixture classes (`Tests/Loader/Fixtures/InvokableController.php`
//! and `MethodActionControllers.php`) are declared as reflection gives
//! them: their members and `#[Route]` attributes.
//!
//! Upstream: symfony/routing Tests/Loader/AttributeRouteControllerLoaderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_routing::loader::AttributeRouteControllerLoader;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const INVOKABLE_CONTROLLER: &str =
    "Symfony\\Component\\Routing\\Tests\\Loader\\Fixtures\\InvokableController";
const METHOD_ACTION_CONTROLLERS: &str =
    "Symfony\\Component\\Routing\\Tests\\Loader\\Fixtures\\MethodActionControllers";

fn route(arguments: PhpArray) -> AttributeMetadata {
    AttributeMetadata {
        class: "Symfony\\Component\\Routing\\Attribute\\Route".to_owned(),
        arguments,
    }
}

fn method(name: &str, attribute: Option<AttributeMetadata>) -> MethodMetadata {
    let mut method = MethodMetadata::public(name);
    method.attributes = attribute.into_iter().collect();
    method
}

/// The fixture classes.
fn classes() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    let mut invokable =
        ClassMetadata::class(INVOKABLE_CONTROLLER).with_method(method("__invoke", None));
    invokable.attributes = vec![route(php_array![
        "path" => "/here",
        "name" => "lol",
        "methods" => php_array!["GET", "POST"],
        "schemes" => php_array!["https"],
    ])];
    registry.add_class(invokable);
    let mut actions = ClassMetadata::class(METHOD_ACTION_CONTROLLERS)
        .with_method(method(
            "post",
            Some(route(
                php_array!["name" => "post", "methods" => php_array!["POST"]],
            )),
        ))
        .with_method(method(
            "put",
            Some(route(php_array![
                "name" => "put",
                "methods" => php_array!["PUT"],
                "priority" => 10,
            ])),
        ));
    actions.attributes = vec![route(php_array!["/the/path"])];
    registry.add_class(actions);
    Arc::new(registry)
}

/// `$route->getDefault('_controller')`.
fn controller(
    collection: &php2rs_rustfony_routing::route_collection::RouteCollection,
    name: &str,
) -> Result<Value, Box<dyn std::error::Error>> {
    let route = collection
        .get(name.as_bytes())?
        .ok_or_else(|| format!("no route {name}"))?;
    Ok(route
        .default_value(b"_controller")
        .cloned()
        .unwrap_or(Value::Null))
}

#[test]
fn testConfigureRouteSetsControllerForInvokable() -> TestResult {
    let loader = AttributeRouteControllerLoader::new(None, classes());
    let collection = loader.load_class(INVOKABLE_CONTROLLER.as_bytes())?;

    assert_eq!(
        Value::from(INVOKABLE_CONTROLLER),
        controller(&collection, "lol")?
    );
    Ok(())
}

#[test]
fn testConfigureRouteSetsControllerForMethod() -> TestResult {
    let loader = AttributeRouteControllerLoader::new(None, classes());
    let collection = loader.load_class(METHOD_ACTION_CONTROLLERS.as_bytes())?;

    assert_eq!(
        Value::string(format!("{METHOD_ACTION_CONTROLLERS}::put")),
        controller(&collection, "put")?
    );
    assert_eq!(
        Value::string(format!("{METHOD_ACTION_CONTROLLERS}::post")),
        controller(&collection, "post")?
    );
    Ok(())
}
