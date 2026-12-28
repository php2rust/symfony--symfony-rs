//! What the tests of the bundle share: the classes that the application
//! declares, and the services that the tests read.
//!
//! Upstream: none

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_key_management::base64_url_safe;
use php2rs_rustfony_key_management::crypto::random_bytes;
use php2rust_doctrine_dbal::{Connection, DriverManager};
use symfony_dependency_injection::bundle_support::service::{Service, add_interfaces, argument};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata,
};
use symfony_dependency_injection::loader::{SharedContainer, lock, shared};
use symfony_dependency_injection::{ContainerBuilder, InvalidBehavior, logger_object};

/// `Speaker::class`.
pub const SPEAKER: &str = "Symfony\\Component\\KeyManagement\\Tests\\Fixtures\\Entity\\Speaker";

/// `Doctrine\DBAL\Connection::class`.
pub const CONNECTION: &str = "Doctrine\\DBAL\\Connection";
/// `Doctrine\DBAL\DriverManager::class`.
pub const DRIVER_MANAGER: &str = "Doctrine\\DBAL\\DriverManager";

const ENTITY: &str = "Doctrine\\ORM\\Mapping\\Entity";

/// Declares the entity `Speaker`, whose reflection
/// `scripts/record.sh key-management-fixtures` recorded.
fn declare_speaker(registry: &mut ClassRegistry) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        symfony_doctrine_bridge::test::recorded_classes::declare(include_str!(
            "data/fixtures.json"
        ))
        .unwrap();
    });
    for class in ["Entity", "Embeddable", "MappedSuperclass"] {
        let class = format!("Doctrine\\ORM\\Mapping\\{class}");
        registry.add_class(ClassMetadata::class(&class));
    }
    let mut speaker = ClassMetadata::class(SPEAKER);
    speaker.attributes.push(AttributeMetadata {
        class: ENTITY.to_owned(),
        arguments: PhpArray::new(),
    });
    registry.add_class(speaker);
}

/// The connection of a service of the class `Doctrine\DBAL\Connection`.
pub fn connection_of(value: &Value) -> Option<Arc<Connection>> {
    Service::<Arc<Connection>>::of(value).map(Arc::clone)
}

/// `DriverManager::getConnection($params)` as the factory of a service.
fn declare_driver_manager(registry: &mut ClassRegistry) {
    let get_connection = |arguments: &PhpArray| {
        let params = argument(arguments, 0, "params");
        let params = params.as_array().cloned().unwrap_or_default();
        let connection = DriverManager::get_connection(params, None).unwrap();
        Ok(Service::new(CONNECTION, Arc::new(connection)).into_value())
    };
    registry.add_class(ClassMetadata::class(CONNECTION));
    registry.add_class(
        ClassMetadata::class(DRIVER_MANAGER).with_method(
            MethodMetadata::public("getConnection")
                .with_static(true)
                .with_implementation(get_connection),
        ),
    );
}

/// The classes of an application that has the component and its bridges.
pub fn registry() -> Arc<ClassRegistry> {
    registry_without("-")
}

/// [`registry`] where the autoloader finds no class of `namespace`.
pub fn registry_without(namespace: &str) -> Arc<ClassRegistry> {
    use symfony_doctrine_dbal_key_management as dbal;

    symfony_bundle_test::registry(|registry| {
        logger_object::register_classes(registry);
        add_interfaces(
            registry,
            &[
                "Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface",
                "Symfony\\Component\\HttpKernel\\DataCollector\\DataCollectorInterface",
                "Symfony\\Bridge\\Doctrine\\SchemaListener\\AbstractSchemaListener",
            ],
        );
        registry.add_class(ClassMetadata::class(
            "Symfony\\Component\\Console\\Application",
        ));
        php2rs_rustfony_key_management::dependency_injection::register_classes(registry);

        if namespace.contains("Bridge\\DoctrineDbal") {
            registry.add_class(ClassMetadata::class("Doctrine\\DBAL\\Types\\Type"));
        } else if namespace.starts_with("Doctrine\\DBAL") {
            registry.add_class(ClassMetadata::class(dbal::EncryptedType::CLASS));
        } else {
            dbal::dependency_injection::register_classes(registry, connection_of, |_| None);
            declare_driver_manager(registry);
        }
        if !namespace.contains("Bridge\\Kmip") {
            symfony_kmip_key_management::dependency_injection::register_classes(registry);
        }
        symfony_aws_key_management::dependency_injection::register_classes(registry);
        symfony_azure_keyvault_key_management::dependency_injection::register_classes(registry);
        symfony_doctrine_orm_key_management::dependency_injection::register_classes(
            registry,
            |_| None,
        );
        symfony_flysystem_key_management::dependency_injection::register_classes(registry);
        symfony_google_cloud_key_management::dependency_injection::register_classes(registry);
        symfony_hashicorp_vault_key_management::dependency_injection::register_classes(registry);
        symfony_scaleway_key_management::dependency_injection::register_classes(registry);
        declare_speaker(registry);
    })
}

/// The compiled container, which gives services at run time.
pub fn share(container: ContainerBuilder) -> SharedContainer {
    let container = shared(container);
    lock(&container).set_shared(Arc::downgrade(&container));
    container
}

/// `$container->get($id)`.
#[track_caller]
pub fn get(container: &SharedContainer, id: &str) -> Value {
    let service = lock(container).get(id, InvalidBehavior::Exception);
    service
        .unwrap_or_else(|e| panic!("{id}: {}: {}", e.class(), e.message()))
        .unwrap()
}

/// `Base64UrlSafe::encode(random_bytes(32))`.
pub fn key() -> String {
    encoded(&random_bytes(32).unwrap())
}

/// `Base64UrlSafe::encode($bytes)`.
pub fn encoded(bytes: &[u8]) -> String {
    base64_url_safe::encode(bytes)
}

/// `$array[$key]`.
#[track_caller]
pub fn item(array: &Value, key: &str) -> Value {
    let item = array
        .as_array()
        .and_then(|array| array.get(&Key::from(key)));
    item.unwrap_or_else(|| panic!("no key {key}: {array:?}"))
        .clone()
}
