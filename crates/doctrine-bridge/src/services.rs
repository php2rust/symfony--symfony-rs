//! Run-time constructors of the services that every Doctrine bundle
//! defines: the bridge's `ContainerAwareEventManager` and
//! `EntityValueResolver`, and doctrine/persistence's `MappingDriverChain`
//! and `ClassNames`.
//!
//! PHP has one class of each name. `DoctrineBundle` and
//! `DoctrineMongoDBBundle` both call [`register_classes`], so that an
//! application with both of them has one constructor for each class too,
//! whichever bundle is registered first.
//!
//! Upstream: none

use std::any::Any;
use std::sync::Arc;

use php_value::{PhpArray, Thrown, Value};
use php2rust_doctrine_event_manager::{EventListener, ListenerError};
use php2rust_doctrine_persistence::ManagerRegistry;
use php2rust_doctrine_persistence::mapping::driver::{
    ClassLocator, ClassNames, MappingDriver, MappingDriverChain,
};
use symfony_dependency_injection::InvalidBehavior;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::container_builder::container_of;
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_http_kernel::services::{ValueResolverObject, arc_of, argument};

use crate::argument_resolver::entity_value_resolver::{ENTITY_VALUE_RESOLVER, EntityValueResolver};
use crate::attribute::map_entity::{MAP_ENTITY, MapEntity};
use crate::container_aware_event_manager::{
    ContainerAwareEventManager, InitialListener, ListenerLocator, ListenerRef,
};
use crate::manager_registry_object::ManagerRegistryObject;
use crate::service_object::{Method, ServiceObject};

/// `Doctrine\Persistence\Mapping\Driver\MappingDriverChain`.
pub const MAPPING_DRIVER_CHAIN: &str = "Doctrine\\Persistence\\Mapping\\Driver\\MappingDriverChain";
/// `Doctrine\Persistence\Mapping\Driver\ClassNames`.
pub const CLASS_NAMES: &str = "Doctrine\\Persistence\\Mapping\\Driver\\ClassNames";

const MAPPING_DRIVER: &str = "Doctrine\\Persistence\\Mapping\\Driver\\MappingDriver";

/// The interfaces of a mapping driver.
pub const DRIVER_INTERFACES: &[&str] = &[MAPPING_DRIVER];

/// A mapping driver service.
pub type DriverObject = ServiceObject<dyn MappingDriver>;

/// A class locator service.
pub type ClassLocatorObject = ServiceObject<dyn ClassLocator>;

/// An event manager service.
pub type EventManagerObject = ServiceObject<ContainerAwareEventManager>;

/// An event listener service of the event manager.
pub type ListenerObject = ServiceObject<dyn EventListener>;

/// An event listener whose service has methods the container calls: they
/// find the listener's own type through `Any`.
pub trait ServiceListener: EventListener + Any {}

impl<T: EventListener + Any> ServiceListener for T {}

/// The service of a [`ServiceListener`].
pub type ServiceListenerObject = ServiceObject<dyn ServiceListener>;

/// The event listener a service is: a [`ListenerObject`] or a
/// [`ServiceListenerObject`].
#[must_use]
pub fn listener_of(value: &Value) -> Option<Arc<dyn EventListener>> {
    ListenerObject::of(value).or_else(|| {
        ServiceListenerObject::of(value).map(|listener| listener as Arc<dyn EventListener>)
    })
}

/// `TypeError` for a constructor argument of the wrong type.
fn type_error(class: &str, position: i64, name: &str, type_name: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{} (${name}) must be of type {type_name}, {} given",
            position + 1,
            given.debug_type()
        ),
    )
}

/// An array argument (`[]` when it is not given).
fn array(arguments: &PhpArray, class: &str, position: i64, name: &str) -> Result<PhpArray> {
    match argument(arguments, position, name) {
        Value::Array(array) => Ok(array),
        Value::Null => Ok(PhpArray::new()),
        other => Err(type_error(class, position, name, "array", &other)),
    }
}

/// The string of a value (`(string)`), lossy.
fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// The class's metadata with the constructor `constructor`.
fn add(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// Adds the constructors of the services to `registry`.
pub fn register_classes(registry: &mut ClassRegistry) {
    add(registry, MAPPING_DRIVER_CHAIN, |_| {
        Ok(mapping_driver_chain())
    });
    add(registry, CLASS_NAMES, |arguments| {
        Ok(class_names(&array(
            arguments,
            CLASS_NAMES,
            0,
            "classNames",
        )?))
    });
    add(registry, ContainerAwareEventManager::CLASS, event_manager);
    add(registry, ENTITY_VALUE_RESOLVER, |arguments| {
        let (registry, defaults, type_aliases) =
            entity_value_resolver_arguments(ENTITY_VALUE_RESOLVER, arguments)?;
        Ok(ValueResolverObject::value(EntityValueResolver::new(
            registry,
            None,
            defaults,
            type_aliases,
        )))
    });
}

/// `new ClassNames($classNames)`.
#[must_use]
pub fn class_names(class_names: &PhpArray) -> Value {
    let locator: Arc<dyn ClassLocator> =
        Arc::new(ClassNames::new(class_names.values().map(string)));
    ClassLocatorObject::value(
        CLASS_NAMES,
        &["Doctrine\\Persistence\\Mapping\\Driver\\ClassLocator"],
        locator,
    )
}

/// `new MappingDriverChain()`.
#[must_use]
pub fn mapping_driver_chain() -> Value {
    let chain: Arc<dyn MappingDriver> = Arc::new(MappingDriverChain::new());
    DriverObject::with_methods(
        MAPPING_DRIVER_CHAIN,
        DRIVER_INTERFACES,
        chain,
        CHAIN_METHODS,
    )
}

/// `TypeError` for an argument of a method.
fn method_type_error(
    method: &str,
    position: usize,
    name: &str,
    type_name: &str,
    given: &Value,
) -> Thrown {
    Thrown::new(
        "TypeError",
        format!(
            "{method}(): Argument #{position} (${name}) must be of type {type_name}, {} given",
            given.debug_type()
        ),
        0,
    )
}

/// The driver that is the first argument of a method of the chain.
fn driver_argument(
    arguments: &[Value],
    method: &str,
    name: &str,
) -> std::result::Result<Arc<dyn MappingDriver>, Thrown> {
    let value = arguments.first().cloned().unwrap_or_default();
    DriverObject::of(&value)
        .ok_or_else(|| method_type_error(method, 1, name, MAPPING_DRIVER, &value))
}

const CHAIN_METHODS: &[Method<dyn MappingDriver>] = &[
    ("addDriver", |chain, args| {
        const METHOD: &str =
            "Doctrine\\Persistence\\Mapping\\Driver\\MappingDriverChain::addDriver";
        let driver = driver_argument(args, METHOD, "nestedDriver")?;
        let namespace = match args.get(1).cloned().unwrap_or_default() {
            value @ Value::String(_) => string(&value),
            other => return Err(method_type_error(METHOD, 2, "namespace", "string", &other)),
        };
        if let Some(chain) = chain.downcast_ref::<MappingDriverChain>() {
            chain.add_driver(driver, &namespace);
        }
        Ok(Value::Null)
    }),
    ("setDefaultDriver", |chain, args| {
        const METHOD: &str =
            "Doctrine\\Persistence\\Mapping\\Driver\\MappingDriverChain::setDefaultDriver";
        let driver = driver_argument(args, METHOD, "driver")?;
        if let Some(chain) = chain.downcast_ref::<MappingDriverChain>() {
            chain.set_default_driver(driver);
        }
        Ok(Value::Null)
    }),
];

/// A function that gets a service of `ContainerAwareEventManager`'s
/// container.
type GetService = Arc<dyn Fn(&str) -> std::result::Result<Value, ListenerError> + Send + Sync>;

/// `ContainerAwareEventManager`'s `ContainerInterface $container`: a
/// service locator, or the `service_container` itself.
fn listener_container(container: &Value) -> Result<GetService> {
    if let Some(locator) = arc_of::<ServiceLocator>(container) {
        return Ok(Arc::new(move |id: &str| {
            locator
                .get(id)
                .map_err(|e| Box::new(Thrown::new(e.class(), e.message(), 0)) as ListenerError)
        }));
    }
    if let Some(container) = container_of(container) {
        return Ok(Arc::new(move |id: &str| {
            container
                .get(id, InvalidBehavior::Exception)
                .map(Option::unwrap_or_default)
                .map_err(|e| Box::new(Thrown::new(e.class(), e.message(), 0)) as ListenerError)
        }));
    }
    Err(type_error(
        ContainerAwareEventManager::CLASS,
        0,
        "container",
        "Psr\\Container\\ContainerInterface",
        container,
    ))
}

/// `new ContainerAwareEventManager($container, $listeners)`.
pub fn event_manager(arguments: &PhpArray) -> Result<Value> {
    let class = ContainerAwareEventManager::CLASS;
    let get = listener_container(&argument(arguments, 0, "container"))?;
    let listeners = array(arguments, class, 1, "listeners")?
        .values()
        .map(initial_listener)
        .collect();
    let locate: ListenerLocator = Arc::new(move |id: &str| {
        let value = get(id)?;
        listener_of(&value).ok_or_else(|| {
            Box::new(Thrown::new(
                "TypeError",
                format!(
                    "The listener \"{id}\" is a {}, not an event listener",
                    value.debug_type()
                ),
                0,
            )) as ListenerError
        })
    });
    Ok(EventManagerObject::value(
        class,
        &["Doctrine\\Common\\EventManager"],
        Arc::new(ContainerAwareEventManager::new(locate, listeners)),
    ))
}

/// An entry of `ContainerAwareEventManager`'s `$listeners`:
/// `[$events, $serviceId]`.
fn initial_listener(entry: &Value) -> InitialListener {
    let Value::Array(entry) = entry else {
        return InitialListener::Other(entry.debug_type());
    };
    let mut values = entry.values();
    match (values.next(), values.next()) {
        (Some(Value::Array(names)), Some(Value::String(id))) => InitialListener::Listener(
            names.values().map(string).collect(),
            ListenerRef::Service(id.to_string_lossy().into_owned()),
        ),
        _ => InitialListener::Other("array".to_owned()),
    }
}

/// The registry, default `MapEntity` and type aliases of an
/// `EntityValueResolver`.
pub type EntityValueResolverArguments =
    (Arc<dyn ManagerRegistry>, MapEntity, Vec<(String, String)>);

/// The arguments of `new EntityValueResolver($registry,
/// $expressionLanguage, $defaults, $typeAliases)`, of the controller's or
/// the console's resolver (`class`): the registry, the default
/// `MapEntity` and the type aliases. An `ExpressionLanguage` service is
/// not ported.
pub fn entity_value_resolver_arguments(
    class: &str,
    arguments: &PhpArray,
) -> Result<EntityValueResolverArguments> {
    let registry = argument(arguments, 0, "registry");
    let registry = ManagerRegistryObject::of(&registry).ok_or_else(|| {
        type_error(
            class,
            0,
            "registry",
            "Doctrine\\Persistence\\ManagerRegistry",
            &registry,
        )
    })?;
    if !argument(arguments, 1, "expressionLanguage").is_null() {
        return Err(Error::new(
            ErrorKind::Other("LogicException".to_owned()),
            format!("{class}: an ExpressionLanguage service is not ported."),
        ));
    }
    let defaults = argument(arguments, 2, "defaults");
    let defaults = if defaults.is_null() {
        MapEntity::default()
    } else {
        MapEntity::of(&defaults)
            .cloned()
            .ok_or_else(|| type_error(class, 2, "defaults", MAP_ENTITY, &defaults))?
    };
    let type_aliases = array(arguments, class, 3, "typeAliases")?
        .iter()
        .map(|(key, value)| (string(&key.to_value()), string(value)))
        .collect();
    Ok((registry, defaults, type_aliases))
}
