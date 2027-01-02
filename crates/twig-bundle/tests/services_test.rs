//! The constructors of the run-time Twig services
//! ([`php2rs_rustfony_twig_bundle::services`]): the `twig` service built from
//! them, and `EnvironmentConfigurator::configure()` (upstream's
//! `twig.date` and `twig.number_format` settings), and the
//! `twig.runtime.escaper` service's safe classes.
//!
//! Upstream: none

use std::slice;

use php2rs_compatibility_tools::value::object::StringableObject;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_twig_bundle::services::{ENVIRONMENT_CONFIGURATOR, register_classes};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_expression_language::application_constants;
use symfony_twig_bridge::service::{CONTAINER_RUNTIME_LOADER, EnvironmentObject};
use twig::runtime::core::php_constant;

const ESCAPER_RUNTIME: &str = "Twig\\Runtime\\EscaperRuntime";

const TEMPLATES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests");

fn construct(registry: &ClassRegistry, class: &str, arguments: &PhpArray) -> Value {
    registry
        .class(class)
        .unwrap()
        .constructor
        .as_ref()
        .unwrap()
        .call(arguments)
        .unwrap()
}

fn registry() -> ClassRegistry {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    registry
}

#[test]
fn the_configurator_sets_the_core_extension_settings() {
    let registry = registry();
    let loader = construct(
        &registry,
        "Twig\\Loader\\FilesystemLoader",
        &php_array![0 => Value::Array(PhpArray::list([Value::from(TEMPLATES)]))],
    );
    let twig = construct(
        &registry,
        "Twig\\Environment",
        &php_array![0 => loader, 1 => Value::Array(php_array!["debug" => true])],
    );
    let configurator = construct(
        &registry,
        ENVIRONMENT_CONFIGURATOR,
        &php_array![
            0 => "d/m/Y",
            1 => "%d jours",
            2 => "Europe/Paris",
            3 => 2,
            4 => ",",
            5 => " ",
        ],
    );
    configurator
        .as_object()
        .unwrap()
        .call_method("configure", slice::from_ref(&twig))
        .unwrap()
        .unwrap();

    let core = EnvironmentObject::of(&twig)
        .unwrap()
        .with_environment(|environment| Ok(environment.core_options().clone()))
        .unwrap();
    assert_eq!([b"d/m/Y".to_vec(), b"%d jours".to_vec()], core.date_formats);
    assert_eq!(Some("Europe/Paris".to_owned()), core.timezone);
    assert_eq!((2, b",".to_vec(), b" ".to_vec()), core.number_format);
}

/// `{{ constant('App\\Order::STATE_NEW') }}`.
#[test]
fn the_templates_know_the_constants_of_the_application() {
    application_constants::define(|constants| {
        constants.define("App\\Order::STATE_NEW", "new".into());
    });
    let registry = registry();
    let loader = "Twig\\Loader\\FilesystemLoader";
    let loader = construct(&registry, loader, &PhpArray::new());
    let twig = construct(&registry, "Twig\\Environment", &php_array![0 => loader]);
    let configurator = construct(&registry, ENVIRONMENT_CONFIGURATOR, &PhpArray::new());
    configurator
        .as_object()
        .unwrap()
        .call_method("configure", slice::from_ref(&twig))
        .unwrap()
        .unwrap();

    let state = EnvironmentObject::of(&twig)
        .unwrap()
        .with_environment(|environment| Ok(php_constant(environment, b"App\\Order::STATE_NEW")))
        .unwrap();
    assert_eq!(state, Some("new".into()));
}

#[test]
fn the_configurator_keeps_the_timezone_when_none_is_set() {
    let registry = registry();
    let loader = construct(
        &registry,
        "Twig\\Loader\\FilesystemLoader",
        &PhpArray::new(),
    );
    let twig = construct(&registry, "Twig\\Environment", &php_array![0 => loader]);
    let configurator = construct(
        &registry,
        ENVIRONMENT_CONFIGURATOR,
        &php_array![0 => "F j, Y H:i", 1 => "%d days", 2 => Value::Null, 3 => 0, 4 => ".", 5 => ","],
    );
    configurator
        .as_object()
        .unwrap()
        .call_method("configure", slice::from_ref(&twig))
        .unwrap()
        .unwrap();

    let core = EnvironmentObject::of(&twig)
        .unwrap()
        .with_environment(|environment| Ok(environment.core_options().timezone.clone()))
        .unwrap();
    assert_eq!(None, core);
}

/// A PSR-11 container of one service (`twig.runtime_loader`'s locator).
#[derive(Debug)]
struct OneService {
    id: &'static str,
    service: Value,
}

impl PhpObject for OneService {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\ServiceLocator"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let known = arguments
            .first()
            .and_then(Value::to_php_string)
            .is_some_and(|id| id.as_bytes() == self.id.as_bytes());
        match name {
            "has" => Some(Ok(Value::Bool(known))),
            "get" if known => Some(Ok(self.service.clone())),
            _ => None,
        }
    }
}

#[test]
fn the_escaper_service_s_safe_classes_reach_the_environment() {
    let registry = registry();
    let escaper = construct(&registry, ESCAPER_RUNTIME, &php_array![0 => "UTF-8"]);
    escaper
        .as_object()
        .unwrap()
        .call_method(
            "addSafeClass",
            &[
                Value::from("App\\SafeHtml"),
                Value::Array(PhpArray::list([Value::from("html")])),
            ],
        )
        .unwrap()
        .unwrap();
    let locator = Value::new_object(OneService {
        id: ESCAPER_RUNTIME,
        service: escaper,
    });
    let runtime_loader = construct(
        &registry,
        CONTAINER_RUNTIME_LOADER,
        &php_array![0 => locator],
    );
    let loader = construct(
        &registry,
        "Twig\\Loader\\FilesystemLoader",
        &PhpArray::new(),
    );
    let twig = construct(&registry, "Twig\\Environment", &php_array![0 => loader]);
    twig.as_object()
        .unwrap()
        .call_method("addRuntimeLoader", slice::from_ref(&runtime_loader))
        .unwrap()
        .unwrap();

    let escape = |class: &str| {
        let value = Value::new_object(StringableObject::new(class, "<b>"));
        EnvironmentObject::of(&twig)
            .unwrap()
            .with_environment(|environment| {
                environment.escaper().escape(&value, b"html", None, true)
            })
            .unwrap()
    };
    assert_eq!(Value::from("<b>"), escape("App\\SafeHtml"));
    assert_eq!(Value::from("&lt;b&gt;"), escape("App\\Other"));
}

/// An application adds `Twig\Extension\StringLoaderExtension` to the
/// environment as a service of its own.
#[test]
fn the_environment_takes_the_string_loader_extension() {
    let registry = registry();
    let loader = construct(
        &registry,
        "Twig\\Loader\\FilesystemLoader",
        &PhpArray::new(),
    );
    let twig = construct(&registry, "Twig\\Environment", &php_array![0 => loader]);
    let extension = construct(
        &registry,
        "Twig\\Extension\\StringLoaderExtension",
        &PhpArray::new(),
    );
    twig.as_object()
        .unwrap()
        .call_method("addExtension", slice::from_ref(&extension))
        .unwrap()
        .unwrap();

    let found = EnvironmentObject::of(&twig)
        .unwrap()
        .with_environment(|environment| {
            Ok(environment
                .function(b"template_from_string")
                .unwrap()
                .is_some())
        })
        .unwrap();
    assert!(found);
}
