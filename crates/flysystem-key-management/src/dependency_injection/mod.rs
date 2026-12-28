//! What the bridge gives `KeyManagementBundle`: its compiler pass, and the
//! constructor of its factory.
//!
//! Upstream: none

mod register_flysystem_storages_pass;

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_dependency_injection::bundle_support::service::{
    Service, add_class, argument, type_error,
};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::to_thrown;
use symfony_dependency_injection::object::downcast;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_key_management::dependency_injection::bridge::BridgePass;
use symfony_key_management::dependency_injection::services::{
    KMS_FACTORY_INTERFACE, resettable_factory_value,
};
use symfony_key_management::exception::{Result, runtime};

pub use self::register_flysystem_storages_pass::RegisterFlysystemStoragesPass;
use crate::{FilesystemReader, FlysystemContainerInterface, FlysystemKmsFactory};

/// `League\\Flysystem\\FilesystemReader`.
const FILESYSTEM_READER: &str = "League\\Flysystem\\FilesystemReader";

/// A storage of the application as a service, for the tag
/// `flysystem.storage` or `key_management.flysystem`.
pub fn filesystem_value(class: impl Into<String>, storage: Arc<dyn FilesystemReader>) -> Value {
    Service::new(class, storage)
        .implementing(&[FILESYSTEM_READER])
        .into_value()
}

/// The storages that a service locator of the container gives.
struct StorageLocator(Value);

impl StorageLocator {
    fn locator(&self) -> Option<&ServiceLocator> {
        downcast::<ServiceLocator>(&self.0)
    }
}

impl FlysystemContainerInterface for StorageLocator {
    fn has(&self, id: &[u8]) -> bool {
        self.locator()
            .is_some_and(|locator| locator.has(&String::from_utf8_lossy(id)))
    }

    fn get(&self, id: &[u8]) -> Result<Arc<dyn FilesystemReader>> {
        let id = String::from_utf8_lossy(id);
        let storage = self
            .locator()
            .map_or(Ok(Value::Null), |locator| locator.get(&id))
            .map_err(to_thrown)?;
        Service::<Arc<dyn FilesystemReader>>::of(&storage)
            .map(Arc::clone)
            .ok_or_else(|| {
                runtime(format!(
                    "The Flysystem service \"{id}\" must be of type {FILESYSTEM_READER}, {} given.",
                    storage.debug_type()
                ))
            })
    }
}

/// Gives `registry` the pass and the factory of the bridge.
pub fn register_classes(registry: &mut ClassRegistry) {
    BridgePass::new::<RegisterFlysystemStoragesPass>()
        .register(registry, RegisterFlysystemStoragesPass::CLASS);

    let class = FlysystemKmsFactory::CLASS;
    add_class(
        registry,
        class,
        &[KMS_FACTORY_INTERFACE],
        move |arguments| {
            let storages = argument(arguments, 0, "flysystems");
            if downcast::<ServiceLocator>(&storages).is_none() {
                let ty = "Psr\\Container\\ContainerInterface";
                return Err(type_error(class, 0, "flysystems", ty, &storages));
            }
            let factory = FlysystemKmsFactory::new(Arc::new(StorageLocator(storages)));
            Ok(resettable_factory_value(class, Arc::new(factory)))
        },
    );
}
