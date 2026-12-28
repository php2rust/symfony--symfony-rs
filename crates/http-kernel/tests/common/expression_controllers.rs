//! `ExpressionsController`, `ExpressionLint\\ExpressionsController`,
//! `ExpressionLint\\InvalidExpressionsController` and
//! `CacheAttributeController` as class metadata, with the constructors of
//! the attributes they have.
//!
//! Upstream: symfony/http-kernel Tests/Fixtures/Controller/ExpressionsController.php Tests/Fixtures/ExpressionLint/ExpressionsController.php Tests/Fixtures/ExpressionLint/InvalidExpressionsController.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_http_kernel::cache_attribute::{self, Cache, Dynamic};
use php2rs_rustfony_http_kernel::map_payload_attribute::MapQueryString;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata, Visibility,
};
use symfony_dependency_injection::{Error, ErrorKind};
use symfony_expression_language::expression::Expression;

pub const EXPRESSIONS_CONTROLLER: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Controller\\ExpressionsController";
pub const LINT_EXPRESSIONS_CONTROLLER: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\ExpressionLint\\ExpressionsController";
pub const INVALID_EXPRESSIONS_CONTROLLER: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\ExpressionLint\\InvalidExpressionsController";
pub const CACHE_ATTRIBUTE_CONTROLLER: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Controller\\CacheAttributeController";

fn attribute(class: &str, arguments: PhpArray) -> AttributeMetadata {
    AttributeMetadata {
        class: class.to_owned(),
        arguments,
    }
}

fn cache(arguments: PhpArray) -> AttributeMetadata {
    attribute(cache_attribute::CLASS, arguments)
}

fn method(
    name: &str,
    parameters: Vec<ParameterMetadata>,
    attributes: Vec<AttributeMetadata>,
) -> MethodMetadata {
    let mut method = MethodMetadata::public(name).with_parameters(parameters);
    method.attributes = attributes;
    method
}

/// `new Cache(...$arguments)` for the arguments that the fixtures have.
fn new_cache(arguments: &PhpArray) -> symfony_dependency_injection::Result<Value> {
    let at = |name: &str| arguments.get(&Key::from(name)).cloned();
    if matches!(at("maxage"), Some(Value::Array(_))) {
        return Err(Error::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "{}::__construct(): Argument #2 ($maxage) must be of type string|int|null, array given",
                cache_attribute::CLASS
            ),
        ));
    }
    let dynamic = |name: &str| {
        at(name).map(|value| match Expression::of(&value) {
            Some(expression) => Dynamic::Expression(expression.clone()),
            None => Dynamic::Value(value),
        })
    };
    let default = Cache::default();
    Ok(Cache {
        public: at("public").map(|public| public.is_truthy()),
        last_modified: dynamic("lastModified"),
        etag: dynamic("etag"),
        r#if: dynamic("if").unwrap_or(default.r#if),
        ..Cache::default()
    }
    .value())
}

/// Declares the controllers and their attributes.
pub fn register(registry: &mut ClassRegistry) {
    registry.add_class(ClassMetadata::class(cache_attribute::CLASS).with_constructor(new_cache));
    registry.add_class(
        ClassMetadata::class(MapQueryString::CLASS).with_constructor(|arguments| {
            Ok(MapQueryString {
                validation_groups: arguments
                    .get(&Key::from("validationGroups"))
                    .cloned()
                    .unwrap_or_default(),
                ..MapQueryString::default()
            }
            .object())
        }),
    );

    let id = || ParameterMetadata::new("id", Some("int"));
    let mut query = ParameterMetadata::new("query", Some("?object")).with_default(Value::Null);
    query.attributes.push(attribute(
        MapQueryString::CLASS,
        php_array!["validationGroups" => Expression::object("\"Default\"")],
    ));
    let mut controller = ClassMetadata::class(EXPRESSIONS_CONTROLLER)
        .with_method(method(
            "show",
            vec![id(), query],
            vec![cache(php_array![
                "etag" => Expression::object("args[\"id\"]"),
                "if" => "request.isMethodSafe()",
            ])],
        ))
        .with_method(method(
            "broken",
            vec![],
            vec![
                // a class that does not exist
                attribute(
                    "Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\Attribute\\NotAnAttribute",
                    php_array![Expression::object("\"missing\"")],
                ),
                cache(php_array!["public" => true]),
            ],
        ))
        .with_method(invalid("invalid"))
        .with_method(
            method(
                "hidden",
                vec![],
                vec![cache(
                    php_array!["etag" => Expression::object("\"private\"")],
                )],
            )
            .with_visibility(Visibility::Private),
        );
    controller.attributes = vec![cache(php_array!["lastModified" => "this.lastModified"])];
    registry.add_class(controller);

    registry.add_class(
        ClassMetadata::class(LINT_EXPRESSIONS_CONTROLLER).with_method(method(
            "show",
            vec![id()],
            vec![cache(php_array![
                "if" => "request.isMethodSafe()",
                "etag" => Expression::object("args[\"id\"]"),
            ])],
        )),
    );
    registry.add_class(
        ClassMetadata::class(INVALID_EXPRESSIONS_CONTROLLER)
            .with_method(method(
                "invalid",
                vec![id()],
                vec![cache(php_array![
                    "if" => "this.ready and",
                    "etag" => Expression::object("id"),
                ])],
            ))
            .with_method(invalid("broken")),
    );
    registry.add_class(ClassMetadata::class(CACHE_ATTRIBUTE_CONTROLLER));
}

/// A method with `#[Cache(maxage: [])]`.
fn invalid(name: &str) -> MethodMetadata {
    method(
        name,
        vec![],
        vec![cache(php_array!["maxage" => Value::Array(PhpArray::new())])],
    )
}

/// The registry of [`register`].
pub fn registry() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    register(&mut registry);
    Arc::new(registry)
}

/// `[$expressionsAreStrings, $variables]`, the options of a property, or
/// `[$variables, $sources]` of a listed expression.
pub fn options(first: impl Into<Value>, second: impl Into<Value>) -> Value {
    Value::Array(PhpArray::list([first.into(), second.into()]))
}

/// A list of names.
pub fn list(names: &[&str]) -> Value {
    Value::Array(PhpArray::list(names.iter().map(|name| Value::from(*name))))
}
