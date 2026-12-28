//! What the bridge gives `KeyManagementBundle`: its compiler passes and the
//! constructors of its listeners.
//!
//! A listener is a [`Service`] of an [`Arc`] of its Rust type: the event
//! manager of the application's connections gets it with [`listener_of`].
//! The crate that has the entity managers as services (the Doctrine bundle)
//! gives [`register_classes`] a function that reads them.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_persistence::php_reflection::ReflectionClass;
use symfony_cache::adapter::SharedAdapter;
use symfony_cache::dependency_injection::pool_of;
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::bundle_support::service::{
    Service, add_class, argument, string_argument, type_error,
};
use symfony_dependency_injection::class_metadata::{ClassRegistry, Reflector};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::exception::{Error, from_thrown, to_thrown};
use symfony_dependency_injection::object::downcast;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_key_management::blind_index::BlindIndexInterface;
use symfony_key_management::dependency_injection::bridge::BridgePass;
use symfony_key_management::dependency_injection::services::{
    BLIND_INDEX_INTERFACE, ENVELOPE_ENCRYPTER_INTERFACE, blind_index_of, envelope_encrypter_of,
    store_source_of,
};
use symfony_key_management::exception::{Result, runtime};

use super::configure_encrypted_columns::PreviousConfigurator;
use super::{ConfigureEncryptedColumns, RegisterBlindIndexesPass, RegisterEncryptedColumnsPass};
use crate::DataKeyStoreSchemaListener;
use crate::event_listener::{
    BlindIndexListener, BlindIndexLocatorInterface, EncryptedColumnListener,
};

/// The entity manager of a service of the container.
pub type ManagerOf = fn(&Value) -> Option<Arc<dyn EntityManagerInterface>>;

type ContainerResult = std::result::Result<Value, Error>;

/// The blind indexes that a service locator of the container gives.
#[derive(Debug)]
struct IndexLocator(Value);

impl IndexLocator {
    fn locator(&self) -> Option<&ServiceLocator> {
        downcast::<ServiceLocator>(&self.0)
    }
}

impl BlindIndexLocatorInterface for IndexLocator {
    fn has(&self, id: &str) -> bool {
        self.locator().is_some_and(|locator| locator.has(id))
    }

    fn get(&self, id: &str) -> Result<Arc<dyn BlindIndexInterface>> {
        let index = self
            .locator()
            .map_or(Ok(Value::Null), |locator| locator.get(id))
            .map_err(to_thrown)?;
        blind_index_of(&index).ok_or_else(|| {
            runtime(format!(
                "The blind index \"{id}\" must be of type {BLIND_INDEX_INTERFACE}, {} given.",
                index.debug_type()
            ))
        })
    }
}

/// The listener of a service that this module made.
pub fn listener_of<T: Send + Sync + 'static>(value: &Value) -> Option<Arc<T>> {
    Service::<Arc<T>>::of(value).map(Arc::clone)
}

/// `new BlindIndexListener($indexes)`.
fn blind_index_listener(arguments: &PhpArray) -> ContainerResult {
    let class = BlindIndexListener::CLASS;
    let indexes = argument(arguments, 0, "indexes");
    if downcast::<ServiceLocator>(&indexes).is_none() {
        let ty = "Psr\\Container\\ContainerInterface";
        return Err(type_error(class, 0, "indexes", ty, &indexes));
    }
    let listener = BlindIndexListener::new(Arc::new(IndexLocator(indexes)));
    Ok(Service::new(class, Arc::new(listener)).into_value())
}

/// `new EncryptedColumnListener($types, $automaticEnvelopes, $cache)`.
fn encrypted_column_listener(arguments: &PhpArray) -> ContainerResult {
    let class = EncryptedColumnListener::CLASS;
    let types = argument(arguments, 0, "types");
    let types = types.as_array().cloned().unwrap_or_default();
    let envelopes = match argument(arguments, 1, "automaticEnvelopes") {
        Value::Null => None,
        given => Some(envelope_encrypter_of(&given).ok_or_else(|| {
            let ty = format!("?{ENVELOPE_ENCRYPTER_INTERFACE}");
            type_error(class, 1, "automaticEnvelopes", &ty, &given)
        })?),
    };
    let cache = match argument(arguments, 2, "cache") {
        Value::Null => None,
        given => Some(SharedAdapter(pool_of(&given).ok_or_else(|| {
            let ty = "?Psr\\Cache\\CacheItemPoolInterface";
            type_error(class, 2, "cache", ty, &given)
        })?)),
    };
    let listener = EncryptedColumnListener::new(types, envelopes, cache);
    Ok(Service::new(class, Arc::new(listener)).into_value())
}

/// `new DataKeyStoreSchemaListener($stores)`.
fn schema_listener(arguments: &PhpArray) -> ContainerResult {
    let stores = argument(arguments, 0, "stores");
    let stores: Vec<Value> = match downcast::<RewindableGenerator>(&stores) {
        Some(generator) => generator
            .get_iterator()
            .map(|entry| entry.map(|(_, store)| store))
            .collect::<std::result::Result<_, _>>()?,
        None => stores
            .as_array()
            .map_or_default(|stores| stores.values().cloned().collect()),
    };
    let stores = stores.iter().filter_map(store_source_of).collect();
    let listener = DataKeyStoreSchemaListener::new(stores);
    Ok(Service::new(DataKeyStoreSchemaListener::CLASS, Arc::new(listener)).into_value())
}

/// A service of the class `ConfigureEncryptedColumns`, which reads an
/// entity manager with the function.
struct ConfiguratorService {
    listener: Arc<EncryptedColumnListener>,
    name: String,
    previous: Value,
    manager_of: ManagerOf,
}

impl ConfiguratorService {
    /// `__invoke($manager)`.
    fn invoke(&self, manager: &Value) -> Result<Value> {
        let Some(given) = (self.manager_of)(manager) else {
            let class = ConfigureEncryptedColumns::CLASS;
            let ty = "Doctrine\\ORM\\EntityManagerInterface";
            return Err(Thrown::new(
                "TypeError",
                format!(
                    "{class}::__invoke(): Argument #1 ($manager) must be of type {ty}, {} given",
                    manager.debug_type()
                ),
                0,
            ));
        };
        let previous = Closure::from_value(&self.previous)
            .cloned()
            .map(|previous| {
                let manager = manager.clone();
                Arc::new(move |_: &_| {
                    let result = previous.invoke(std::slice::from_ref(&manager));
                    result.map(drop).map_err(to_thrown)
                }) as PreviousConfigurator
            });
        let configurator =
            ConfigureEncryptedColumns::new(Arc::clone(&self.listener), &*self.name, previous);
        configurator.invoke(&given)?;
        Ok(Value::Null)
    }
}

/// `new ConfigureEncryptedColumns($listener, $name, $previous)`.
fn configure_encrypted_columns(arguments: &PhpArray, manager_of: ManagerOf) -> ContainerResult {
    let class = ConfigureEncryptedColumns::CLASS;
    let listener = argument(arguments, 0, "listener");
    let listener = listener_of(&listener).ok_or_else(|| {
        type_error(
            class,
            0,
            "listener",
            EncryptedColumnListener::CLASS,
            &listener,
        )
    })?;
    let previous = argument(arguments, 2, "previous");
    if !previous.is_null() && Closure::from_value(&previous).is_none() {
        return Err(type_error(class, 2, "previous", "?Closure", &previous));
    }
    let service = ConfiguratorService {
        listener,
        name: string_argument(arguments, 1, "name").unwrap_or_default(),
        previous,
        manager_of,
    };
    Ok(Service::new(class, service)
        .with_methods(&["__invoke"], |service, _, arguments| {
            Some(service.invoke(arguments.first().unwrap_or(&Value::Null)))
        })
        .into_value())
}

/// Gives `registry` the passes, the listeners and the configurator of the
/// bridge: `manager_of` reads the entity managers of the container.
pub fn register_classes(registry: &mut ClassRegistry, manager_of: ManagerOf) {
    BridgePass::new::<RegisterBlindIndexesPass>()
        .register(registry, RegisterBlindIndexesPass::CLASS);
    BridgePass::new::<RegisterEncryptedColumnsPass>()
        .with_autoconfigure(Arc::new(|definition, _, reflector| {
            let Reflector::Class(class) = reflector else {
                return Ok(());
            };
            let class = ReflectionClass::new(&class.name)
                .map_err(|thrown| from_thrown(&thrown.class, &thrown.message.to_string_lossy()))?;
            RegisterEncryptedColumnsPass::autoconfigure(definition, &class)
        }))
        .register(registry, RegisterEncryptedColumnsPass::CLASS);

    add_class(
        registry,
        BlindIndexListener::CLASS,
        &[],
        blind_index_listener,
    );
    add_class(
        registry,
        EncryptedColumnListener::CLASS,
        &[],
        encrypted_column_listener,
    );
    add_class(
        registry,
        DataKeyStoreSchemaListener::CLASS,
        &[],
        schema_listener,
    );
    let class = ConfigureEncryptedColumns::CLASS;
    add_class(registry, class, &[], move |arguments| {
        configure_encrypted_columns(arguments, manager_of)
    });
}
