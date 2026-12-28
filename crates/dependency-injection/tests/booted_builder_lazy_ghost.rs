//! A lazy service of a shared builder is a lazy ghost where PHP 8.4's
//! `LazyServiceInstantiator` makes one (`isProxyCandidate()`: a class
//! that exists, no factory, no wither, no `proxy` tag) and the class
//! registry has the class's `newLazyGhost()` code; else it is a lazy
//! proxy. The ghost is made over the constructor arguments; its
//! initializer does the rest of the creation on it (method calls,
//! configurator), and the builder keeps sharing it.
//!
//! Upstream: none

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, GhostInitializer, MethodMetadata,
};
use php2rs_rustfony_dependency_injection::container_interface::InvalidBehavior;
use php2rs_rustfony_dependency_injection::object::downcast;
use php2rs_rustfony_dependency_injection::service_object::is_uninitialized_lazy_object;
use php2rs_rustfony_dependency_injection::{ContainerBuilder, Reference};

const GHOSTED: &str = "App\\Ghosted";
const CONFIGURATOR: &str = "App\\Configurator";

/// An instance of `App\Ghosted`, made a lazy ghost by its class's code.
#[derive(Default)]
struct Ghosted {
    arguments: PhpArray,
    initializer: Mutex<Option<GhostInitializer>>,
    calls: Mutex<Vec<String>>,
}

impl std::fmt::Debug for Ghosted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ghosted").finish_non_exhaustive()
    }
}

impl Ghosted {
    fn calls(&self) -> Vec<String> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn is_uninitialized(&self) -> bool {
        self.initializer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some()
    }
}

impl PhpObject for Ghosted {
    fn class(&self) -> &str {
        GHOSTED
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["setFoo".to_owned()]
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, php2rs_compatibility_tools::value::Thrown>> {
        let argument = arguments
            .first()
            .and_then(Value::to_php_string)
            .map_or_default(|s| s.to_string_lossy().into_owned());
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(format!("{name}({argument})"));
        Some(Ok(Value::Null))
    }
}

/// `ReflectionClass::initializeLazyObject($ghost)`.
fn initialize(ghost: &Value) {
    let initializer = downcast::<Ghosted>(ghost)
        .unwrap()
        .initializer
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    if let Some(initializer) = initializer {
        initializer(ghost).unwrap();
    }
}

fn classes() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    registry.add_class(
        ClassMetadata::class(GHOSTED)
            .with_method(MethodMetadata::public("__construct"))
            .with_method(MethodMetadata::public("setFoo"))
            .with_method(MethodMetadata::public("create").with_static(true))
            .with_constructor(|arguments| {
                Ok(Value::new_object(Ghosted {
                    arguments: arguments.clone(),
                    ..Ghosted::default()
                }))
            })
            .with_lazy_ghost(|arguments, initializer| {
                Ok(Value::new_object(Ghosted {
                    arguments: arguments.clone(),
                    initializer: Mutex::new(Some(initializer)),
                    ..Ghosted::default()
                }))
            }),
    );
    registry.add_class(
        ClassMetadata::class(CONFIGURATOR).with_method(
            MethodMetadata::public("configure")
                .with_static(true)
                .with_implementation(|arguments| {
                    let service = arguments.values().next().cloned().unwrap_or_default();
                    service
                        .as_object()
                        .unwrap()
                        .call_method("setFoo", &[Value::from("configured")]);
                    Ok(Value::Null)
                }),
        ),
    );
    Arc::new(registry)
}

/// A compiled builder, shared as a kernel holds it, with the public lazy
/// service `foo`.
fn booted(configure: impl FnOnce(&mut ContainerBuilder)) -> Arc<Mutex<ContainerBuilder>> {
    let mut builder = ContainerBuilder::new();
    builder.set_class_registry(classes());
    builder.set_parameter("bar", Value::from("BAR")).unwrap();
    builder
        .register("foo", Some(GHOSTED))
        .unwrap()
        .set_public(true)
        .set_lazy(true)
        .set_arguments(php_array![42])
        .add_method_call("setFoo", php_array!["%bar%"], false)
        .unwrap();
    configure(&mut builder);
    builder.compile(false).unwrap();
    let shared = Arc::new(Mutex::new(builder));
    shared.lock().unwrap().set_shared(Arc::downgrade(&shared));
    shared
}

fn get(container: &Arc<Mutex<ContainerBuilder>>, id: &str) -> Value {
    container
        .lock()
        .unwrap()
        .get(id, InvalidBehavior::Exception)
        .unwrap()
        .unwrap()
}

#[test]
fn a_lazy_service_whose_class_can_be_a_ghost_is_its_lazy_ghost() {
    let container = booted(|_| {});

    let foo = get(&container, "foo");
    let ghost = downcast::<Ghosted>(&foo).expect("the ghost itself, not a proxy");
    assert!(ghost.is_uninitialized());
    assert!(Value::from(42).identical(ghost.arguments.values().next().unwrap()));
    assert_eq!(ghost.calls(), Vec::<String>::new());
    assert!(container.lock().unwrap().initialized("foo"));

    initialize(&foo);

    assert!(!ghost.is_uninitialized());
    assert_eq!(ghost.calls(), ["setFoo(BAR)"]);
    assert!(foo.identical(&get(&container, "foo")));
}

#[test]
fn the_ghost_initializer_runs_the_configurator() {
    let container = booted(|builder| {
        builder
            .get_definition("foo")
            .unwrap()
            .set_configurator(php_array![CONFIGURATOR, "configure"]);
    });

    let foo = get(&container, "foo");
    initialize(&foo);

    assert_eq!(
        downcast::<Ghosted>(&foo).unwrap().calls(),
        ["setFoo(BAR)", "setFoo(configured)"]
    );
}

#[test]
fn a_lazy_service_with_a_factory_is_a_lazy_proxy() {
    let container = booted(|builder| {
        builder
            .get_definition("foo")
            .unwrap()
            .set_factory(php_array![GHOSTED, "create"]);
    });

    let foo = get(&container, "foo");
    assert!(downcast::<Ghosted>(&foo).is_none());
    assert!(is_uninitialized_lazy_object(&foo));
}

#[test]
fn a_service_referencing_the_ghost_gets_the_ghost() {
    let container = booted(|builder| {
        builder
            .register("bar", Some("stdClass"))
            .unwrap()
            .set_public(true)
            .set_property("foo", Value::from(Reference::new("foo")));
    });

    let foo = get(&container, "foo");
    let bar = get(&container, "bar");
    let held = bar.as_object().unwrap().property(b"foo").unwrap();
    assert!(foo.identical(&held));
    assert!(downcast::<Ghosted>(&foo).unwrap().is_uninitialized());
}
