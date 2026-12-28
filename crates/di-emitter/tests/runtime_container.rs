//! `compile_container()`, the compiled container of the DI port's
//! run-time `Container`: what it refuses at build time. What it creates
//! is proven against `ContainerBuilder::get()` by
//! fixtures/compiled-container.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_di_emitter::build_support::watched_paths;
use php2rs_rustfony_di_emitter::{
    DumperParameters, Error, Graph, Location, RuntimeConfig, compile_container,
};
use symfony_config::resource::FileResource;
use symfony_dependency_injection::argument::{
    IteratorArgument, ServiceClosureArgument, ServiceLocatorArgument,
};
use symfony_dependency_injection::container_builder::Resource;
use symfony_dependency_injection::{ContainerBuilder, Reference};

/// A compiled container with public services `a` (class `A`) and `b`
/// (class `B`), changed by `edit` after compilation.
fn refusal(edit: impl FnOnce(&mut ContainerBuilder)) -> Error {
    let mut cb = ContainerBuilder::new();
    for (id, class) in [("a", "A"), ("b", "B")] {
        cb.register(id, Some(class)).unwrap().set_public(true);
    }
    cb.compile(false).unwrap();
    edit(&mut cb);
    let refused = Graph::from_container_builder(&cb, &DumperParameters::from_seed(b""))
        .and_then(|graph| compile_container(&graph, &RuntimeConfig::default()));
    match refused {
        Ok(_) => panic!("compiled"),
        Err(e) => e,
    }
}

#[test]
fn a_lazy_service_tagged_proxy_without_an_interface_is_refused() {
    let e = refusal(|cb| {
        cb.get_definition("a")
            .unwrap()
            .set_lazy(true)
            .add_tag("proxy", php2rs_compatibility_tools::value::PhpArray::new());
    });
    assert_eq!(
        e.message,
        "the lazy service \"a\" tagged \"proxy\" without an interface is not created by a compiled container yet"
    );
    assert_eq!(e.location, Location::Service("a".into()));
}

#[test]
fn an_env_parameter_inside_an_array_is_refused() {
    let mut cb = ContainerBuilder::new();
    cb.register("a", Some("A")).unwrap().set_public(true);
    cb.set_parameter(
        "list",
        Value::Array(php2rs_compatibility_tools::value::PhpArray::list([
            Value::from("%env(FOO)%"),
        ])),
    )
    .unwrap();
    cb.compile(false).unwrap();
    let e = Graph::from_container_builder(&cb, &DumperParameters::from_seed(b""))
        .and_then(|graph| compile_container(&graph, &RuntimeConfig::default()))
        .unwrap_err();
    assert_eq!(
        e.message,
        "a parameter holding %env()% inside an array is not resolved by a compiled container yet"
    );
    assert_eq!(e.location, Location::Parameter("list".into()));
}

#[test]
fn closures_iterators_locators_lazy_services_and_env_parameters_are_compiled() {
    let mut cb = ContainerBuilder::new();
    cb.register("b", Some("B")).unwrap().set_public(true);
    cb.register("lazy", Some("L"))
        .unwrap()
        .set_public(true)
        .set_lazy(true);
    cb.register("a", Some("A"))
        .unwrap()
        .set_public(true)
        .add_argument(ServiceClosureArgument::new(Value::from(Reference::new("b"))).to_value())
        .add_argument(
            IteratorArgument::new(php2rs_compatibility_tools::value::PhpArray::list([
                Value::from(Reference::new("b")),
            ]))
            .to_value(),
        )
        .add_argument(
            ServiceLocatorArgument::new(php2rs_compatibility_tools::value::PhpArray::from_iter([
                (
                    php2rs_compatibility_tools::value::Key::from("b"),
                    Value::from(Reference::new("b")),
                ),
            ]))
            .to_value(),
        );
    cb.set_parameter("name", Value::from("%env(NAME)%"))
        .unwrap();
    cb.compile(false).unwrap();
    let graph = Graph::from_container_builder(&cb, &DumperParameters::from_seed(b"")).unwrap();
    let code = compile_container(&graph, &RuntimeConfig::default())
        .unwrap()
        .code;
    assert!(code.contains("Closure::object("));
    assert!(code.contains("RewindableGenerator::new("));
    assert!(code.contains("ServiceLocator::argument("));
    assert!(code.contains("lazy_proxy("));
    assert!(code.contains("dynamic_parameters"));
    assert!(code.contains("get_env(\"NAME\")"));
}

#[test]
fn a_service_tracked_for_reset_is_refused() {
    let e = refusal(|cb| {
        cb.get_definition("a").unwrap().add_tag(
            "container.tracked_for_reset",
            php2rs_compatibility_tools::value::PhpArray::new(),
        );
    });
    assert_eq!(
        e.message,
        "the service \"a\" tagged \"container.tracked_for_reset\" is not created by a compiled container yet"
    );
}

#[test]
fn a_missing_service_is_a_build_error() {
    let e = refusal(|cb| {
        cb.get_definition("a")
            .unwrap()
            .add_argument(Reference::new("missing"));
    });
    assert_eq!(
        e.message,
        "The service \"a\" has a dependency on a non-existent service \"missing\"."
    );
}

#[test]
fn the_watched_paths_are_the_resources_files_once() {
    // Tests run in the crate's directory.
    let file: Resource = Arc::new(FileResource::new(b"Cargo.toml").unwrap());
    let paths = watched_paths(&[file.clone(), file]);
    assert_eq!(paths.len(), 1);
    assert!(paths[0].is_absolute() && paths[0].ends_with("Cargo.toml"));
}
