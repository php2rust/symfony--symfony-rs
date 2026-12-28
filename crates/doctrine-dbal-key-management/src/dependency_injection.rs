//! The constructors of the services that `KeyManagementBundle` defines with
//! this bridge (feature `dependency-injection`).
//!
//! This crate knows no connection object and no type object of a container.
//! The crate that has them (the Doctrine bundle) tells
//! [`register_classes`] how to read them.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rust_doctrine_dbal::Connection;
use php2rust_doctrine_dbal::types::Type;
use symfony_clock::object::clock_of;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::bundle_support::service::{
    Service, add_class, argument, type_error,
};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_key_management::dependency_injection::services::{
    DATA_KEY_STORE_INTERFACE, ENVELOPE_ENCRYPTER_INTERFACE, REWRAPPABLE_DATA_KEY_STORE_INTERFACE,
    client_locator_of, container_error, envelope_encrypter_of, store_value,
};

use crate::{DataKeyStore, DataKeyStoreOptions, EncryptedType};

/// `Doctrine\\DBAL\\Connection`.
const CONNECTION: &str = "Doctrine\\DBAL\\Connection";
/// `Doctrine\\DBAL\\Types\\Type`.
const TYPE: &str = "Doctrine\\DBAL\\Types\\Type";

/// The connection of a container's service.
pub type ConnectionOf = fn(&Value) -> Option<Arc<Connection>>;
/// The type of a container's service.
pub type TypeOf = fn(&Value) -> Option<Arc<dyn Type>>;

fn text(arguments: &PhpArray, position: i64, name: &str) -> PhpString {
    argument(arguments, position, name)
        .to_php_string()
        .unwrap_or_default()
}

/// The optional arguments of `new DataKeyStore()`.
fn options(arguments: &PhpArray) -> Result<DataKeyStoreOptions> {
    let mut options = DataKeyStoreOptions::default();
    if let Value::String(table) = argument(arguments, 5, "table") {
        options.table = table.to_string_lossy().into_owned();
    }
    if let Value::Int(bytes) = argument(arguments, 6, "keyBytes") {
        options.key_bytes = bytes;
    }
    if arguments.contains_key(&7.into()) || arguments.contains_key(&"maxAgeSeconds".into()) {
        options.max_age_seconds = match argument(arguments, 7, "maxAgeSeconds") {
            Value::Int(seconds) => Some(seconds),
            _ => None,
        };
    }
    let clock = argument(arguments, 8, "clock");
    if !clock.is_null() {
        let given = clock_of(&clock).ok_or_else(|| {
            let ty = "?Psr\\Clock\\ClockInterface";
            type_error(DataKeyStore::CLASS, 8, "clock", ty, &clock)
        })?;
        options.clock = Some(given);
    }
    options.bind_wrapping_context = argument(arguments, 9, "bindWrappingContext").is_truthy();
    Ok(options)
}

/// `new DataKeyStore(...)`.
fn data_key_store(arguments: &PhpArray, connection_of: ConnectionOf) -> Result<Value> {
    let connection = argument(arguments, 0, "connection");
    let clients = argument(arguments, 1, "clients");
    let secrets = match argument(arguments, 4, "secret") {
        Value::Array(secrets) => secrets,
        secret => PhpArray::list([secret]),
    };
    let store = DataKeyStore::new(
        connection_of(&connection).ok_or_else(|| {
            type_error(
                DataKeyStore::CLASS,
                0,
                "connection",
                CONNECTION,
                &connection,
            )
        })?,
        client_locator_of(&clients).ok_or_else(|| {
            let ty = "Psr\\Container\\ContainerInterface";
            type_error(DataKeyStore::CLASS, 1, "clients", ty, &clients)
        })?,
        text(arguments, 2, "client"),
        text(arguments, 3, "masterKeyId"),
        secrets.values().filter_map(Value::to_php_string),
        options(arguments)?,
    )
    .map_err(|thrown| container_error(&thrown))?;
    Ok(store_value(Arc::new(store), DataKeyStore::forget))
}

/// `new EncryptedType($parentType, $envelopes, $key, $typeName)`.
fn encrypted_type(arguments: &PhpArray, type_of: TypeOf) -> Result<Value> {
    let parent = argument(arguments, 0, "parentType");
    let envelopes = argument(arguments, 1, "envelopes");
    let type_name = argument(arguments, 3, "typeName");
    let ty = EncryptedType::new(
        type_of(&parent)
            .or_else(|| encrypted_type_of(&parent))
            .ok_or_else(|| type_error(EncryptedType::CLASS, 0, "parentType", TYPE, &parent))?,
        envelope_encrypter_of(&envelopes).ok_or_else(|| {
            let ty = ENVELOPE_ENCRYPTER_INTERFACE;
            type_error(EncryptedType::CLASS, 1, "envelopes", ty, &envelopes)
        })?,
        text(arguments, 2, "key"),
        type_name
            .to_php_string()
            .filter(|_| !type_name.is_null())
            .as_ref()
            .map(PhpString::as_bytes),
    )
    .map_err(|thrown| container_error(&thrown))?;
    Ok(
        Service::new(EncryptedType::CLASS, Arc::new(ty) as Arc<dyn Type>)
            .implementing(&[TYPE])
            .into_value(),
    )
}

/// The type of a service of the class `EncryptedType`.
pub fn encrypted_type_of(value: &Value) -> Option<Arc<dyn Type>> {
    Service::<Arc<dyn Type>>::of(value).map(Arc::clone)
}

/// Gives `registry` the store and the encrypted type: `connection_of` and
/// `type_of` read the connections and the types of the container.
pub fn register_classes(
    registry: &mut ClassRegistry,
    connection_of: ConnectionOf,
    type_of: TypeOf,
) {
    if registry.class(TYPE).is_none() {
        registry.add_class(ClassMetadata::class(TYPE).with_abstract(true));
    }
    add_class(
        registry,
        DataKeyStore::CLASS,
        &[
            DATA_KEY_STORE_INTERFACE,
            REWRAPPABLE_DATA_KEY_STORE_INTERFACE,
        ],
        move |arguments| data_key_store(arguments, connection_of),
    );
    if registry.class(EncryptedType::CLASS).is_none() {
        registry.add_class(ClassMetadata::class(EncryptedType::CLASS).with_parent(TYPE));
    }
    add_class(registry, EncryptedType::CLASS, &[], move |arguments| {
        encrypted_type(arguments, type_of)
    });
}
