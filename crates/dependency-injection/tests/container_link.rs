//! A service keeps its container as long as a caller holds it, and the two
//! are freed together (`container_link`). What PHP does with a kernel's
//! services is in `FrameworkBundle`'s `held_services.rs`.
//!
//! Upstream: none

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::argument::{
    IteratorArgument, RewindableGenerator, ServiceClosureArgument, ServiceLocatorArgument,
};
use php2rs_rustfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use php2rs_rustfony_dependency_injection::closure::Closure;
use php2rs_rustfony_dependency_injection::container::{Container, ContainerClass, ServiceFactory};
use php2rs_rustfony_dependency_injection::container_builder::{
    ServiceContainer, container_handle_of,
};
use php2rs_rustfony_dependency_injection::container_interface::ContainerInterface;
use php2rs_rustfony_dependency_injection::exception::Result;
use php2rs_rustfony_dependency_injection::object::downcast;
use php2rs_rustfony_dependency_injection::service_locator::{self, ServiceLocator};
use php2rs_rustfony_dependency_injection::service_object::ServiceObject;
use php2rs_rustfony_dependency_injection::{ContainerBuilder, InvalidBehavior, Reference};
use rstest::rstest;
use symfony_expression_language::Expression;

fn get(container: &dyn ContainerInterface, id: &str) -> Value {
    container
        .get(id, InvalidBehavior::Exception)
        .unwrap()
        .unwrap()
}

fn same(a: &Value, b: &Value) -> bool {
    a.identical(b)
}

fn weak(object: &Value) -> Weak<dyn PhpObject> {
    Arc::downgrade(object.as_object().unwrap())
}

/// The services of both containers below: `app` holds a closure that gives
/// `other`, `other` holds one that gives `app`, and `leaf` holds nothing.
/// `user` holds `app`.
const SERVICES: [(&str, &[&str], &[&str]); 4] = [
    ("app", &["other", "leaf", "user", "app"], &[]),
    ("other", &["app"], &[]),
    ("leaf", &[], &[]),
    ("user", &[], &["app"]),
];

/// A `ContainerBuilder` as a booted kernel shares it.
fn builder() -> Arc<dyn ContainerInterface> {
    let mut builder = ContainerBuilder::new();
    for (id, asked, held) in SERVICES {
        let service = builder.register(id, Some("stdClass")).unwrap();
        service.set_public(true);
        for id in asked {
            let closure = ServiceClosureArgument::new(Reference::new(*id).into());
            service.set_property(id, closure.to_value());
        }
        for id in held {
            service.set_property(id, Reference::new(*id));
        }
    }
    builder.compile(false).unwrap();
    share(builder)
}

fn share(builder: ContainerBuilder) -> Arc<dyn ContainerInterface> {
    let shared = Arc::new(Mutex::new(builder));
    shared.lock().unwrap().set_shared(Arc::downgrade(&shared));
    shared
}

/// The same services in a compiled container.
fn compiled() -> Arc<dyn ContainerInterface> {
    let factory = |id: &'static str, asked: &'static [&str], held: &'static [&str]| {
        let factory: ServiceFactory = Arc::new(move |c: &Container| {
            let mut service = ServiceObject::new("stdClass");
            for id in asked {
                let container = c.downgrade();
                let closure = Closure::object(move |_| {
                    let container = container.upgrade().unwrap();
                    Ok(container.get(id, InvalidBehavior::Exception)?.unwrap())
                });
                service = service.with_property(id, closure);
            }
            for id in held {
                let held = c.get(id, InvalidBehavior::Exception)?.unwrap();
                service = service.with_property(id, held);
            }
            Ok(c.store_service(id, service.into_value()))
        });
        factory
    };
    Container::from_class(
        None,
        ContainerClass {
            method_map: SERVICES
                .iter()
                .map(|(id, ..)| ((*id).to_owned(), (*id).to_owned()))
                .collect(),
            methods: SERVICES
                .iter()
                .map(|&(id, asked, held)| (id.to_owned(), factory(id, asked, held)))
                .collect(),
            ..ContainerClass::default()
        },
    )
}

fn property(service: &Value, name: &str) -> Value {
    service
        .as_object()
        .unwrap()
        .properties()
        .get(&name.into())
        .cloned()
        .unwrap_or_else(|| panic!("{name}"))
}

/// Calls the closure in the property `name`.
fn ask(service: &Value, name: &str) -> Value {
    Closure::from_value(&property(service, name))
        .unwrap()
        .invoke(&[])
        .unwrap()
}

#[rstest]
#[case::builder(builder)]
#[case::compiled(compiled)]
fn a_held_service_keeps_its_container(#[case] container: fn() -> Arc<dyn ContainerInterface>) {
    let container = container();
    let app = get(&*container, "app");
    let leaf = weak(&get(&*container, "leaf"));
    drop(container);

    let other = ask(&app, "other");
    // Survivors keep their identity: the container gives the object the
    // caller holds.
    assert!(same(&app, &ask(&app, "app")));
    assert!(same(&app, &ask(&other, "app")));
    assert!(same(&other, &ask(&app, "other")));
    // One made later is given the object the caller holds too.
    let user = ask(&app, "user");
    assert!(same(&app, &property(&user, "app")));
    // `leaf`, which the container keeps, is the one it had.
    assert!(same(
        &Value::Object(leaf.upgrade().unwrap()),
        &ask(&app, "leaf")
    ));

    let services = [weak(&app), weak(&other), weak(&user), leaf];
    drop((app, other, user));
    for service in services {
        assert_eq!(0, service.strong_count());
    }
}

/// The difference from PHP, whose container keeps every service: `other`,
/// which asks the container, is made again once nobody holds it, without
/// its state. `leaf`, which does not, keeps it.
#[rstest]
#[case::builder(builder)]
#[case::compiled(compiled)]
fn a_service_that_nobody_holds_is_made_again(
    #[case] container: fn() -> Arc<dyn ContainerInterface>,
) {
    let container = container();
    let app = get(&*container, "app");
    let other = weak(&get(&*container, "other"));
    let leaf = weak(&get(&*container, "leaf"));
    assert_ne!(0, other.strong_count());

    drop(container);

    assert_eq!(0, other.strong_count());
    assert_ne!(0, leaf.strong_count());
    let again = ask(&app, "other");
    assert!(same(&again, &ask(&app, "other")));
    let again = weak(&{ again });
    assert_eq!(0, again.strong_count());
}

#[rstest]
#[case::builder(builder)]
#[case::compiled(compiled)]
fn a_container_whose_services_nobody_holds_is_freed(
    #[case] container: fn() -> Arc<dyn ContainerInterface>,
) {
    let container = container();
    let services = SERVICES.map(|(id, ..)| weak(&get(&*container, id)));
    let container = {
        let weak = Arc::downgrade(&container);
        drop(container);
        weak
    };
    assert_eq!(0, container.strong_count());
    for service in services {
        assert_eq!(0, service.strong_count());
    }
}

/// A caller may hold several services, and the container lives until the
/// last of them goes, also on another thread.
#[rstest]
#[case::builder(builder)]
#[case::compiled(compiled)]
fn the_last_service_frees_the_container(#[case] container: fn() -> Arc<dyn ContainerInterface>) {
    let container = container();
    let app = get(&*container, "app");
    let other = get(&*container, "other");
    let leaf = weak(&get(&*container, "leaf"));
    drop(container);
    drop(app);

    std::thread::spawn(move || {
        let app = ask(&other, "app");
        assert!(same(&other, &ask(&app, "other")));
    })
    .join()
    .unwrap();

    assert_eq!(0, leaf.strong_count());
}

/// Iterators, locators and `service_container` keep the builder too, and a
/// generator's `use (&$inlineServices)` holds nothing back.
#[test]
fn iterators_and_locators_keep_the_builder() {
    let mut builder = ContainerBuilder::new();
    let mut classes = ClassRegistry::new();
    service_locator::register_classes(&mut classes);
    builder.set_class_registry(Arc::new(classes));
    let reference = |id: &str| Value::from(Reference::new(id));
    builder.register("leaf", Some("stdClass")).unwrap();
    builder
        .register("child", Some("stdClass"))
        .unwrap()
        .set_property("app", Reference::new("app"));
    builder
        .register("app", Some("stdClass"))
        .unwrap()
        .set_public(true)
        .set_property(
            "iterator",
            IteratorArgument::new(PhpArray::list([reference("leaf"), reference("child")]))
                .to_value(),
        )
        .set_property(
            "locator",
            ServiceLocatorArgument::new(php_array!["child" => reference("child")]).to_value(),
        )
        .set_property("container", Reference::new("service_container"));
    builder.compile(false).unwrap();
    let container = share(builder);
    let app = get(&*container, "app");
    let first = weak(&app);
    drop(container);

    {
        let iterator = property(&app, "iterator");
        let iterator = downcast::<RewindableGenerator>(&iterator).unwrap();
        for _ in 0..2 {
            let services: Vec<(Value, Value)> =
                iterator.get_iterator().map(|pair| pair.unwrap()).collect();
            assert_eq!(2, services.len());
            assert!(same(&app, &property(&services[1].1, "app")));
        }
    }
    let locator = property(&app, "locator");
    let child = downcast::<ServiceLocator>(&locator)
        .unwrap()
        .get("child")
        .unwrap();
    assert!(same(&app, &property(&child, "app")));
    let container = property(&app, "container");
    let handle = container_handle_of(&container).unwrap();
    assert!(same(&app, &get(&*handle, "app")));

    drop((app, child, container, locator));
    // the handle is the last one
    let app = get(&*handle, "app");
    assert!(!same(&Value::Null, &app));
    assert_eq!(0, first.strong_count());
    let app = weak(&{ app });
    drop(handle);
    assert_eq!(0, app.strong_count());
}

/// The `container` an expression keeps is the builder itself; a service
/// whose expression keeps nothing is not taken for one that holds it.
#[test]
fn an_expression_may_keep_the_builder() {
    let mut builder = ContainerBuilder::new();
    for (id, expression) in [
        ("leaf", "null"),
        ("keeps", "container"),
        ("uses", "service(\"leaf\")"),
    ] {
        builder
            .register(id, Some("stdClass"))
            .unwrap()
            .set_public(true)
            .set_property("value", Expression::object(expression));
    }
    builder.compile(false).unwrap();
    let container = share(builder);
    let keeps = get(&*container, "keeps");
    let uses = weak(&get(&*container, "uses"));
    drop(container);

    // the container that `keeps` holds still keeps `uses`
    assert!(uses.strong_count() > 0);
    let handle = container_handle_of(&property(&keeps, "value")).unwrap();
    assert!(same(&keeps, &get(&*handle, "keeps")));
    assert!(same(
        &get(&*handle, "leaf"),
        &property(&get(&*handle, "uses"), "value")
    ));

    drop(handle);
    let keeps = weak(&{ keeps });
    assert_eq!(0, keeps.strong_count());
    assert_eq!(0, uses.strong_count());
}

/// An object whose destructor asks the container for a service.
struct Destructed {
    container: ServiceContainer,
    ran: Arc<AtomicUsize>,
}

impl std::fmt::Debug for Destructed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Destructed")
    }
}

impl PhpObject for Destructed {
    fn class(&self) -> &'static str {
        "Destructed"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

impl Drop for Destructed {
    fn drop(&mut self) {
        // It would hang if the container were locked.
        if let Some(container) = self.container.upgrade() {
            let _ = container.get("leaf", InvalidBehavior::Null);
        }
        self.ran.fetch_add(1, Ordering::SeqCst);
    }
}

/// No lock of the container is held while the services are dropped.
#[rstest]
fn a_destructor_may_ask_the_container(#[values(false, true)] reset: bool) {
    let ran = Arc::new(AtomicUsize::new(0));
    let mut classes = ClassRegistry::new();
    classes.add_class(ClassMetadata::class("Destructed").with_constructor({
        let ran = Arc::clone(&ran);
        move |arguments| -> Result<Value> {
            let container = arguments.values().next().cloned().unwrap_or_default();
            Ok(Value::new_object(Destructed {
                container: ServiceContainer::from_value(&container).unwrap(),
                ran: Arc::clone(&ran),
            }))
        }
    }));
    let mut builder = ContainerBuilder::new();
    builder.set_class_registry(Arc::new(classes));
    builder
        .register("leaf", Some("stdClass"))
        .unwrap()
        .set_public(true);
    builder
        .register("destructed", Some("Destructed"))
        .unwrap()
        .set_public(true)
        .add_argument(Reference::new("service_container"));
    builder.compile(false).unwrap();
    let container = share(builder);
    get(&*container, "destructed");
    assert_eq!(0, ran.load(Ordering::SeqCst));

    if reset {
        container.as_container().unwrap().reset();
        assert_eq!(1, ran.load(Ordering::SeqCst));
    }
    drop(container);
    assert_eq!(1, ran.load(Ordering::SeqCst));
}
