//! The services that `DoctrineBundle` and `DoctrineMongoDBBundle` share:
//! the driver chain takes any bundle's driver, and the event manager any
//! bundle's listener.
//!
//! Upstream: none

use std::any::Any;
use std::sync::{Arc, Mutex};

use php_value::{PhpArray, Thrown, Value};
use php2rust_doctrine_event_manager::{
    EventArgs, EventListener, EventManagerInterface, ListenerError,
};
use php2rust_doctrine_persistence::mapping::ClassMetadata;
use php2rust_doctrine_persistence::mapping::driver::MappingDriver;
use rstest::{fixture, rstest};
use symfony_dependency_injection::{
    ClassRegistry, LocatorEntry, Result as DiResult, ServiceLocator,
};
use symfony_doctrine_bridge::argument_resolver::entity_value_resolver::ENTITY_VALUE_RESOLVER;
use symfony_doctrine_bridge::container_aware_event_manager::ContainerAwareEventManager;
use symfony_doctrine_bridge::service_object::{Method, ServiceObject};
use symfony_doctrine_bridge::services::{
    CLASS_NAMES, ClassLocatorObject, DRIVER_INTERFACES, DriverObject, EventManagerObject,
    ListenerObject, MAPPING_DRIVER_CHAIN, ServiceListener, ServiceListenerObject, register_classes,
};

/// A driver of a bundle: it knows the class `name`.
struct OneClassDriver {
    name: &'static str,
}

impl MappingDriver for OneClassDriver {
    fn load_metadata_for_class(&self, _: &str, _: &dyn ClassMetadata) -> Result<(), Thrown> {
        Ok(())
    }

    fn get_all_class_names(&self) -> Result<Vec<String>, Thrown> {
        Ok(vec![self.name.to_owned()])
    }

    fn is_transient(&self, class_name: &str) -> Result<bool, Thrown> {
        Ok(class_name != self.name)
    }
}

fn driver(class: &str, name: &'static str) -> Value {
    let driver: Arc<dyn MappingDriver> = Arc::new(OneClassDriver { name });
    DriverObject::value(class, DRIVER_INTERFACES, driver)
}

/// The classes as two bundles register them, one after the other.
#[fixture]
fn classes() -> ClassRegistry {
    let mut classes = ClassRegistry::new();
    register_classes(&mut classes);
    let mut second = ClassRegistry::new();
    register_classes(&mut second);
    classes.adopt_implementations(&second);
    classes
}

/// `new $class(...$arguments)`.
fn create(classes: &ClassRegistry, class: &str, arguments: &PhpArray) -> DiResult<Value> {
    let metadata = classes.class(class).unwrap();
    metadata.constructor.as_ref().unwrap().call(arguments)
}

fn call(object: &Value, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    object
        .as_object()
        .unwrap()
        .call_method(method, arguments)
        .unwrap()
}

#[rstest]
fn the_chain_takes_the_drivers_of_both_bundles(classes: ClassRegistry) {
    let chain = create(&classes, MAPPING_DRIVER_CHAIN, &PhpArray::new()).unwrap();
    for (driver_class, name, namespace) in [
        (
            "Doctrine\\ORM\\Mapping\\Driver\\AttributeDriver",
            "App\\Entity\\Post",
            "App\\Entity",
        ),
        (
            "Doctrine\\ODM\\MongoDB\\Mapping\\Driver\\AttributeDriver",
            "App\\Document\\Post",
            "App\\Document",
        ),
    ] {
        let arguments = [driver(driver_class, name), Value::from(namespace)];
        assert!(call(&chain, "addDriver", &arguments).unwrap().is_null());
    }

    let chain = DriverObject::of(&chain).unwrap();
    assert_eq!(
        chain.get_all_class_names().unwrap(),
        ["App\\Entity\\Post", "App\\Document\\Post"]
    );
}

#[rstest]
fn the_chain_refuses_what_is_no_driver(classes: ClassRegistry) {
    let chain = create(&classes, MAPPING_DRIVER_CHAIN, &PhpArray::new()).unwrap();
    let error = call(&chain, "addDriver", &[Value::from("x"), Value::from("App")]).unwrap_err();
    assert_eq!(error.class, "TypeError");
    assert_eq!(
        error.message.to_string_lossy(),
        "Doctrine\\Persistence\\Mapping\\Driver\\MappingDriverChain::addDriver(): Argument #1 ($nestedDriver) must be of type Doctrine\\Persistence\\Mapping\\Driver\\MappingDriver, string given"
    );
}

#[rstest]
fn class_names_are_a_class_locator(classes: ClassRegistry) {
    let names = PhpArray::list([Value::from("App\\Entity\\Post")]);
    let arguments = PhpArray::list([Value::Array(names)]);
    let locator = create(&classes, CLASS_NAMES, &arguments).unwrap();
    assert_eq!(
        ClassLocatorObject::of(&locator)
            .unwrap()
            .get_class_names()
            .unwrap(),
        ["App\\Entity\\Post"]
    );
}

#[rstest]
#[case::its_class("Doctrine\\Persistence\\Mapping\\Driver\\MappingDriverChain", true)]
#[case::leading_backslash("\\Doctrine\\Persistence\\Mapping\\Driver\\MappingDriverChain", true)]
#[case::any_case("doctrine\\persistence\\mapping\\driver\\mappingdriver", true)]
#[case::another_class("Doctrine\\ORM\\Mapping\\Driver\\AttributeDriver", false)]
fn an_object_is_an_instance_of(
    classes: ClassRegistry,
    #[case] class: &str,
    #[case] expected: bool,
) {
    let chain = create(&classes, MAPPING_DRIVER_CHAIN, &PhpArray::new()).unwrap();
    assert_eq!(chain.as_object().unwrap().instance_of(class), expected);
}

#[derive(Default)]
struct Listener {
    calls: Mutex<Vec<String>>,
}

impl EventListener for Listener {
    fn call(&self, event_name: &str, _: &dyn EventArgs) -> Result<(), ListenerError> {
        self.calls.lock().unwrap().push(event_name.to_owned());
        Ok(())
    }
}

/// `record($call)`: a method the container calls.
const LISTENER_METHODS: &[Method<dyn ServiceListener>] = &[("record", |listener, args| {
    if let (Some(listener), Some(Value::String(call))) = (
        (listener as &dyn Any).downcast_ref::<Listener>(),
        args.first(),
    ) {
        let call = call.to_string_lossy().into_owned();
        listener.calls.lock().unwrap().push(call);
    }
    Ok(Value::Null)
})];

/// The `$listeners` entry of the service `id` for `loadClassMetadata`.
fn entry(id: &str) -> Value {
    let events = PhpArray::list([Value::from("loadClassMetadata")]);
    Value::Array(PhpArray::list([Value::Array(events), Value::from(id)]))
}

fn locator(services: Vec<(&str, Value)>) -> Value {
    let entries = services
        .into_iter()
        .map(|(id, service)| {
            let entry = LocatorEntry::new(move |_| Ok(service.clone()));
            (id.to_owned(), entry)
        })
        .collect();
    ServiceLocator::new(entries).into_value()
}

#[rstest]
fn the_event_manager_calls_both_kinds_of_listener_services(classes: ClassRegistry) {
    let plain = Arc::new(Listener::default());
    let with_methods = Arc::new(Listener::default());
    let object = ServiceListenerObject::with_methods(
        "App\\WithMethods",
        &[],
        Arc::clone(&with_methods) as Arc<dyn ServiceListener>,
        LISTENER_METHODS,
    );
    call(&object, "record", &[Value::from("configured")]).unwrap();
    let container = locator(vec![
        (
            "plain",
            ListenerObject::value(
                "App\\Plain",
                &[],
                Arc::clone(&plain) as Arc<dyn EventListener>,
            ),
        ),
        ("with_methods", object),
    ]);
    let listeners = PhpArray::list([entry("plain"), entry("with_methods")]);
    let arguments = PhpArray::list([container, Value::Array(listeners)]);

    let manager = create(&classes, ContainerAwareEventManager::CLASS, &arguments).unwrap();
    let manager = EventManagerObject::of(&manager).unwrap();
    manager.dispatch_event("loadClassMetadata", None).unwrap();

    assert_eq!(*plain.calls.lock().unwrap(), ["loadClassMetadata"]);
    assert_eq!(
        *with_methods.calls.lock().unwrap(),
        ["configured", "loadClassMetadata"]
    );
}

#[rstest]
fn a_service_that_is_no_listener_is_refused(classes: ClassRegistry) {
    let container = locator(vec![(
        "x",
        ServiceObject::value("App\\NoListener", &[], Arc::new(1_i32)),
    )]);
    let listeners = PhpArray::list([entry("x")]);
    let arguments = PhpArray::list([container, Value::Array(listeners)]);
    let manager = create(&classes, ContainerAwareEventManager::CLASS, &arguments).unwrap();
    let error = EventManagerObject::of(&manager)
        .unwrap()
        .dispatch_event("loadClassMetadata", None)
        .unwrap_err();
    assert!(
        error.to_string().contains("not an event listener"),
        "{error}"
    );
}

#[rstest]
fn the_entity_value_resolver_needs_a_registry(classes: ClassRegistry) {
    let error = create(&classes, ENTITY_VALUE_RESOLVER, &PhpArray::new()).unwrap_err();
    assert_eq!(error.class(), "TypeError");
    assert_eq!(
        error.message(),
        "Symfony\\Bridge\\Doctrine\\ArgumentResolver\\EntityValueResolver::__construct(): Argument #1 ($registry) must be of type Doctrine\\Persistence\\ManagerRegistry, null given"
    );
}
