//! The constructors of the run-time Twig services
//! ([`symfony_twig_bundle::services`]): the `twig` service built from
//! them, and `EnvironmentConfigurator::configure()` (upstream's
//! `twig.date` and `twig.number_format` settings).
//!
//! Upstream: none

use std::slice;

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_twig_bridge::service::EnvironmentObject;
use symfony_twig_bundle::services::{ENVIRONMENT_CONFIGURATOR, register_classes};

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
