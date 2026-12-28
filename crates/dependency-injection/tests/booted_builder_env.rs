//! A booted kernel's container is its compiled `ContainerBuilder`, shared
//! (no container is dumped). Its `%env()%` parameters resolve as the
//! dumped container's do: through the processors of the
//! `container.env_var_processors_locator` service (here an
//! `EnvVarProcessor` service whose loaders are services), and a
//! `Closure::fromCallable([service_container, 'getEnv'])` service reads
//! env vars the same way (`FrameworkBundle`'s `container.getenv`).
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::argument::{IteratorArgument, ServiceClosureArgument};
use php2rs_rustfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use php2rs_rustfony_dependency_injection::closure::Closure;
use php2rs_rustfony_dependency_injection::container_interface::{
    ContainerInterface, InvalidBehavior,
};
use php2rs_rustfony_dependency_injection::{ContainerBuilder, Reference};

/// An env var loader whose variables are fixed.
#[derive(Debug)]
struct Secrets;

impl PhpObject for Secrets {
    fn class(&self) -> &'static str {
        "Secrets"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("loadEnvVars").then(|| {
            Ok(Value::Array(
                php_array!["SYMFONY_RS_LOADED_SECRET" => "from-loader"],
            ))
        })
    }
}

/// A compiled, shared builder with `FrameworkBundle`'s env var services and
/// the parameter `secret` = `%env(SYMFONY_RS_LOADED_SECRET)%`.
fn booted() -> Arc<Mutex<ContainerBuilder>> {
    let mut registry = ClassRegistry::new();
    php2rs_rustfony_dependency_injection::service_locator::register_classes(&mut registry);
    php2rs_rustfony_dependency_injection::env_var_classes::register_classes(&mut registry);
    registry.add_class(
        ClassMetadata::class("Secrets").with_constructor(|_| Ok(Value::new_object(Secrets))),
    );
    registry.add_class(ClassMetadata::class("Closure"));

    let mut builder = ContainerBuilder::new();
    builder.set_class_registry(Arc::new(registry));
    builder
        .set_parameter("secret", "%env(SYMFONY_RS_LOADED_SECRET)%")
        .unwrap();
    builder.register("secrets", Some("Secrets")).unwrap();
    builder
        .register(
            "secrets.env_var_loader",
            Some("Symfony\\Component\\DependencyInjection\\StaticEnvVarLoader"),
        )
        .unwrap()
        .add_argument(Reference::new("secrets"));
    builder
        .register(
            "container.env_var_processor",
            Some("Symfony\\Component\\DependencyInjection\\EnvVarProcessor"),
        )
        .unwrap()
        .add_argument(Reference::new("service_container"))
        .add_argument(
            IteratorArgument::new(PhpArray::list([Value::from(Reference::new(
                "secrets.env_var_loader",
            ))]))
            .to_value(),
        );
    builder
        .register(
            "container.env_var_processors_locator",
            Some("Symfony\\Component\\DependencyInjection\\ServiceLocator"),
        )
        .unwrap()
        .set_public(true)
        .add_argument(Value::Array(php_array![
            "string" => ServiceClosureArgument::new(Reference::new("container.env_var_processor").into()).to_value(),
        ]));
    builder
        .register("container.getenv", Some("Closure"))
        .unwrap()
        .set_public(true)
        .set_factory(Value::Array(php_array!["Closure", "fromCallable"]))
        .add_argument(Value::Array(php_array![
            Value::from(Reference::new("service_container")),
            "getEnv",
        ]));
    builder.compile(false).unwrap();

    let shared = Arc::new(Mutex::new(builder));
    shared.lock().unwrap().set_shared(Arc::downgrade(&shared));
    shared
}

#[test]
fn env_parameters_resolve_through_the_env_var_processors_service() {
    let container = booted();

    assert_eq!(
        container.get_parameter("secret").unwrap(),
        Value::from("from-loader")
    );
    assert!(container.initialized("container.env_var_processors_locator"));
}

#[test]
fn a_closure_from_callable_service_calls_the_method() {
    let container = booted();

    let getenv = container
        .get("container.getenv", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let closure = Closure::from_value(&getenv).expect("a closure");

    assert_eq!(
        closure
            .invoke(&[Value::from("SYMFONY_RS_LOADED_SECRET")])
            .unwrap(),
        Value::from("from-loader")
    );
}

/// A service and the `RewindableGenerator` it takes hold each other
/// through the generator's `use (&$inlineServices)`; they are freed with
/// the container, as PHP's cycle collector frees them.
#[test]
fn a_service_with_a_generator_is_freed_with_the_container() {
    let mut builder = ContainerBuilder::new();
    builder.register("loader", Some("stdClass")).unwrap();
    builder
        .register("app", Some("stdClass"))
        .unwrap()
        .set_public(true)
        .set_property(
            "loaders",
            IteratorArgument::new(PhpArray::list([Value::from(Reference::new("loader"))]))
                .to_value(),
        );
    builder.compile(false).unwrap();
    let container = Arc::new(Mutex::new(builder));
    container
        .lock()
        .unwrap()
        .set_shared(Arc::downgrade(&container));

    let app = container
        .get("app", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let freed = Arc::downgrade(app.as_object().expect("an object"));
    drop(app);
    assert_ne!(0, freed.strong_count());

    drop(container);
    assert_eq!(0, freed.strong_count());
}
