//! Port of Symfony\Component\HttpKernel\Tests\DependencyInjection\RegisterCompiledExpressionLanguagesPassTest.php.
//!
//! `CompiledExpressionLanguage` is class metadata only: the pass writes
//! definitions, and does not create a service.
//!
//! Upstream: symfony/http-kernel Tests/DependencyInjection/RegisterCompiledExpressionLanguagesPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_http_kernel::cache_attribute;
use php2rs_rustfony_http_kernel::cache_warmer::expression_collector::ExpressionCollector;
use php2rs_rustfony_http_kernel::dependency_injection::RegisterCompiledExpressionLanguagesPass;
use php2rs_rustfony_http_kernel::rate_limit_attribute_listener::RateLimit;
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, ErrorKind, Reference, Result};

use crate::expression_controllers::{
    self, CACHE_ATTRIBUTE_CONTROLLER, EXPRESSIONS_CONTROLLER, list, options,
};

const EXPRESSION_LANGUAGE: &str = "Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage";
const COMPILED_EXPRESSION_LANGUAGE: &str =
    "Symfony\\Component\\ExpressionLanguage\\CompiledExpressionLanguage";
const EXPRESSION_LANGUAGE_CACHE_WARMER: &str =
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\ExpressionLanguageCacheWarmer";
const TAG: &str = "expression_language.compiled";
const CONTROLLER_TAG: &str = "controller.service_arguments";
const COLLECTOR: &str = "expression_language.collector";
const CACHE_WARMER: &str = "expression_language.cache_warmer";
const LINT_COMMAND: &str = "console.command.expression_lint";

/// `createContainer($debug)`.
fn create_container(debug: bool) -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    expression_controllers::register(&mut registry);
    registry.add_class(ClassMetadata::class("stdClass"));
    registry.add_class(ClassMetadata::class(EXPRESSION_LANGUAGE));
    registry.add_class(
        ClassMetadata::class(COMPILED_EXPRESSION_LANGUAGE).with_parent(EXPRESSION_LANGUAGE),
    );

    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container.set_parameter("kernel.debug", debug).unwrap();
    let empty = || Value::Array(PhpArray::new());
    let collector = || Value::from(Reference::new(COLLECTOR));
    for (id, class, arguments) in [
        (
            COLLECTOR,
            ExpressionCollector::CLASS,
            vec![empty(), empty(), empty()],
        ),
        (
            CACHE_WARMER,
            EXPRESSION_LANGUAGE_CACHE_WARMER,
            vec![empty(), empty(), collector()],
        ),
        (LINT_COMMAND, "stdClass", vec![empty(), collector()]),
    ] {
        container
            .register(id, Some(class))
            .unwrap()
            .set_arguments(PhpArray::list(arguments));
    }
    container
}

fn process(container: &mut ContainerBuilder) -> Result<()> {
    RegisterCompiledExpressionLanguagesPass::new().process(container)
}

fn definition(container: &ContainerBuilder, id: &str) -> Definition {
    container.get_definition(id).unwrap()
}

fn argument(container: &ContainerBuilder, id: &str, index: i64) -> Value {
    definition(container, id).argument(index).unwrap()
}

#[track_caller]
fn assert_equals(expected: &Value, actual: &Value) {
    assert!(phpunit_equals(expected, actual), "{expected:?}\n{actual:?}");
}

/// `new IteratorArgument([$id => new Reference($id), ...])`.
fn expression_languages(ids: &[&str]) -> Value {
    let mut references = PhpArray::new();
    for id in ids {
        references.insert(*id, Value::from(Reference::new(*id)));
    }
    Value::from(IteratorArgument::new(references))
}

/// Registers the services of `testProcess()`.
fn register_services(container: &mut ContainerBuilder) {
    container
        .register("app.expression_language", Some(EXPRESSION_LANGUAGE))
        .unwrap()
        .add_tag(TAG, PhpArray::new());
    let hashed = container
        .register("App\\ExpressionLanguage", Some(EXPRESSION_LANGUAGE))
        .unwrap();
    hashed.set_lazy(true);
    for tag in [
        PhpArray::new(),
        php_array![
            "expressions" => list(&["a", "b"]),
            "attributes" => php_array![cache_attribute::CLASS => list(&["etag"])],
        ],
        php_array![
            "expressions" => list(&["b", "c"]),
            "variables" => list(&["x"]),
            "source" => "tag three",
            "attributes" => php_array![RateLimit::CLASS => list(&["key"])],
            "string_expressions" => php_array![cache_attribute::CLASS => list(&["if"])],
        ],
        php_array![
            "expressions" => list(&["c"]),
            "variables" => list(&["x", "y"]),
            "source" => "the configuration",
        ],
        php_array![
            "attributes" => php_array![RateLimit::CLASS => list(&["key"])],
            "variables" => list(&["z"]),
        ],
    ] {
        hashed.add_tag(TAG, tag);
    }
    container
        .register(
            "app.untagged_expression_language",
            Some(EXPRESSION_LANGUAGE),
        )
        .unwrap();
    container
        .register("app.controller", Some(EXPRESSIONS_CONTROLLER))
        .unwrap()
        .add_tag(CONTROLLER_TAG, PhpArray::new());
    container
        .register("app.parent_controller", Some(CACHE_ATTRIBUTE_CONTROLLER))
        .unwrap();
    container
        .set_definition(
            "app.child_controller",
            Definition::child("app.parent_controller"),
        )
        .unwrap()
        .add_tag(CONTROLLER_TAG, PhpArray::new());
    container
        .register(EXPRESSIONS_CONTROLLER, Some(EXPRESSIONS_CONTROLLER))
        .unwrap()
        .add_tag(CONTROLLER_TAG, PhpArray::new());
}

#[test]
fn testProcess() {
    let mut container = create_container(false);
    register_services(&mut container);

    process(&mut container).unwrap();

    let file = "%kernel.build_dir%/expression_language/app.expression_language.php".to_owned();
    let hashed_file = format!(
        "%kernel.build_dir%/expression_language/{}.php",
        ContainerBuilder::hash(&Value::from("App\\ExpressionLanguage"))
    );
    let decorator = definition(&container, ".app.expression_language.compiled");
    assert_eq!(
        Some(COMPILED_EXPRESSION_LANGUAGE),
        decorator.class().as_deref()
    );
    let decorated = decorator.decorated_service().unwrap();
    assert_eq!(
        ("app.expression_language", None, 0),
        (
            decorated.id.as_str(),
            decorated.renamed_id.as_deref(),
            decorated.priority
        )
    );
    assert_equals(
        &options(Reference::new(".inner"), file.as_str()),
        &Value::Array(decorator.arguments()),
    );
    assert!(decorator.is_lazy());
    let hashed = definition(&container, ".App\\ExpressionLanguage.compiled");
    assert_eq!(
        Value::from(hashed_file.as_str()),
        hashed.argument(1).unwrap()
    );
    assert!(hashed.is_lazy());
    assert!(!container.has_definition(".app.untagged_expression_language.compiled"));

    let languages = expression_languages(&["app.expression_language", "App\\ExpressionLanguage"]);
    assert_equals(&languages, &argument(&container, CACHE_WARMER, 0));
    assert_eq!(
        Value::Array(php_array![
            "app.expression_language" => file,
            "App\\ExpressionLanguage" => hashed_file,
        ]),
        argument(&container, CACHE_WARMER, 1)
    );
    assert_equals(&languages, &argument(&container, LINT_COMMAND, 0));

    assert_eq!(
        list(&[EXPRESSIONS_CONTROLLER, CACHE_ATTRIBUTE_CONTROLLER]),
        argument(&container, COLLECTOR, 0)
    );
    assert_eq!(
        Value::Array(php_array!["App\\ExpressionLanguage" => php_array![
            cache_attribute::CLASS => php_array![
                "etag" => options(false, Value::Null),
                "if" => options(true, list(&["x"])),
            ],
            RateLimit::CLASS => php_array!["key" => options(false, list(&["x", "z"]))],
        ]]),
        argument(&container, COLLECTOR, 1)
    );
    assert_eq!(
        Value::Array(php_array!["App\\ExpressionLanguage" => php_array![
            "a" => options(Value::Null, list(&[])),
            "b" => options(Value::Null, list(&["tag three"])),
            "c" => options(list(&["x", "y"]), list(&["tag three", "the configuration"])),
        ]]),
        argument(&container, COLLECTOR, 2)
    );
}

#[test]
fn testRemovesTheServicesWhenNoExpressionLanguageIsTagged() {
    let mut container = create_container(false);
    container
        .register("app.controller", Some(EXPRESSIONS_CONTROLLER))
        .unwrap()
        .add_tag(CONTROLLER_TAG, PhpArray::new());

    process(&mut container).unwrap();

    for id in [COLLECTOR, CACHE_WARMER, LINT_COMMAND] {
        assert!(!container.has_definition(id), "{id}");
    }
}

#[test]
fn testRemovesTheWarmerInDebugMode() {
    let mut container = create_container(true);
    container
        .register("app.expression_language", Some(EXPRESSION_LANGUAGE))
        .unwrap()
        .add_tag(
            TAG,
            php_array!["expressions" => list(&["a"]), "variables" => list(&["a"])],
        );

    process(&mut container).unwrap();

    assert_eq!(
        PhpArray::new(),
        definition(&container, "app.expression_language").arguments()
    );
    assert_equals(
        &options(Reference::new(".inner"), Value::Null),
        &Value::Array(definition(&container, ".app.expression_language.compiled").arguments()),
    );
    assert!(!container.has_definition(CACHE_WARMER));
    assert_equals(
        &expression_languages(&["app.expression_language"]),
        &argument(&container, LINT_COMMAND, 0),
    );
    assert_eq!(
        Value::Array(php_array!["app.expression_language" => php_array![
            "a" => options(list(&["a"]), list(&[])),
        ]]),
        argument(&container, COLLECTOR, 2)
    );
}

/// The message of the `InvalidArgumentException` for a tagged service of
/// `class`.
fn invalid_class(class: &str) -> String {
    let mut container = create_container(false);
    container
        .register("app.expression_language", Some(class))
        .unwrap()
        .add_tag(TAG, PhpArray::new());
    let e = process(&mut container).unwrap_err();
    assert!(e.is(&ErrorKind::InvalidArgument), "{e:?}");
    e.message().as_str().to_owned()
}

#[test]
fn testThrowsWhenTheTaggedServiceIsNotAnExpressionLanguage() {
    assert_eq!(
        "Service \"app.expression_language\" tagged \"expression_language.compiled\" must be an instance of \"Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage\".",
        invalid_class("stdClass")
    );
}

#[test]
fn testThrowsWhenTheClassOfTheTaggedServiceCannotBeFound() {
    assert_eq!(
        "Class \"App\\MissingExpressionLanguage\" used for service \"app.expression_language\" cannot be found.",
        invalid_class("App\\MissingExpressionLanguage")
    );
}
