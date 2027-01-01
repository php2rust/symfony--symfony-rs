//! Port of `RegisterEncryptedColumnsPassTest`.
//!
//! The entity manager of
//! `testTheCompiledConfiguratorPreservesThePreviousCallback` comes from a
//! class that the test declares, and the container is not dumped.
//!
//! Upstream: symfony/doctrine-orm-key-management Tests/DependencyInjection/RegisterEncryptedColumnsPassTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::path::realpath;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_doctrine_orm_key_management::dependency_injection::RegisterEncryptedColumnsPass;
use php2rs_rustfony_doctrine_orm_key_management::dependency_injection::services::{
    listener_of, register_classes,
};
use php2rs_rustfony_doctrine_orm_key_management::event_listener::EncryptedColumnListener;
use php2rust_doctrine_dbal::Configuration as DbalConfiguration;
use php2rust_doctrine_event_manager::{EventListenerRegistry as _, EventManager};
use php2rust_doctrine_orm::entity_manager::EntityManager;
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_orm::events::LOAD_CLASS_METADATA;
use php2rust_doctrine_orm::mapping::driver::AttributeDriver;
use php2rust_doctrine_persistence::php_reflection::ReflectionClass;
use symfony_dependency_injection::bundle_support::register_run_time_classes;
use symfony_dependency_injection::bundle_support::service::{
    Service, add_class as declare_class, argument as argument_of,
};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata,
};
use symfony_dependency_injection::compiler::CompilerPassInterface as _;
use symfony_dependency_injection::loader::{lock, shared};
use symfony_dependency_injection::{
    ContainerBuilder, Definition, InvalidBehavior, Reference, Result,
};
use symfony_key_management::dependency_injection::services::store_value;
use symfony_key_management::test::{InMemoryDataKeyStore, InMemoryDataKeyStoreOptions};
use symfony_key_management::{Envelope, StoredEnvelopeEncrypter};

use crate::automatic_encrypted_column_test::Driver;
use crate::support::{self, fixture};

const TAG: &str = "key_management.encrypted_column";
const LISTENER: &str = "key_management.encrypted_column_listener";
const TYPES: &str = ".key_management.doctrine_dbal.types";
const CLASSES: &str = ".key_management.encrypted_column_classes";
const ENTITY: &str = "EncryptedColumnsEntity";
const ADDRESS: &str = "EncryptedColumnsAddress";

/// `['type' => $type, 'key' => $key]`.
fn ty(ty: &str, key: &str) -> Value {
    Value::Array(php_array!["type" => ty, "key" => key])
}

/// `['key' => $key, 'type' => $type]`.
fn tag(key: impl Into<Value>, ty: &str) -> PhpArray {
    php_array!["key" => key.into(), "type" => ty]
}

/// `createContainer($types)`.
fn create_container(types: Option<PhpArray>) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    container
        .register(LISTENER, Some(EncryptedColumnListener::CLASS))
        .unwrap()
        .set_arguments(php_array![Value::Array(php_array![])]);
    if let Some(types) = types {
        container.set_parameter(TYPES, Value::Array(types)).unwrap();
    }
    container
}

/// A mapped class with its encrypted columns.
fn add_class(container: &mut ContainerBuilder, id: &str, short: &str, tags: Vec<PhpArray>) {
    let definition = container.register(id, Some(&fixture(short))).unwrap();
    for attributes in tags {
        definition.add_resource_tag(TAG, attributes);
    }
}

fn process(container: &mut ContainerBuilder) -> Result<()> {
    RegisterEncryptedColumnsPass.process(container)
}

#[track_caller]
fn assert_refused(container: &mut ContainerBuilder, message: &str) {
    let e = process(container).unwrap_err();
    assert_eq!(e.class(), "LogicException");
    assert!(e.message().contains(message), "{}", e.message());
}

fn argument(container: &ContainerBuilder, index: i64) -> Value {
    let listener = container.get_definition(LISTENER).unwrap();
    listener.argument(index).unwrap()
}

/// `autoconfigure()` of the fixture `short`.
fn autoconfigure(short: &str) -> Definition {
    let definition = Definition::child("");
    let class = ReflectionClass::new(&fixture(short)).unwrap();
    RegisterEncryptedColumnsPass::autoconfigure(&definition, &class).unwrap();
    definition
}

#[test]
fn testAClassIsTaggedWithTheKeyAndTheTypeOfEachEncryptedColumn() {
    let definition = autoconfigure(ENTITY);

    let expected = [
        ("person.contact", "string"),
        ("person.contact", "text"),
        ("person.contact", "datetime_immutable"),
        ("person.email", "string"),
    ];
    let expected = expected.map(|(key, ty)| Value::Array(tag(key, ty)));
    assert_eq!(definition.tag(TAG), PhpArray::list(expected));
    // an entity is a resource, not a service
    assert!(definition.has_tag("container.excluded"));
}

#[test]
fn testAnEmbeddableIsTaggedLikeAnEntity() {
    let expected = Value::Array(tag("person.address", "string"));
    assert_eq!(autoconfigure(ADDRESS).tag(TAG), PhpArray::list([expected]));
}

#[test]
fn testAClassWithoutEncryptedColumnIsLeftAlone() {
    assert_eq!(autoconfigure("PlainEntity").tags(), php_array![]);
}

#[test]
fn testEachKeyAndTypeGetsOneEncryptedType() {
    let mut container = create_container(Some(php_array![]));
    add_class(
        &mut container,
        ".abstract.person",
        ENTITY,
        vec![
            tag("person.contact", "string"),
            tag("person.contact", "text"),
        ],
    );
    add_class(
        &mut container,
        ".abstract.address",
        ADDRESS,
        vec![tag("person.contact", "string")],
    );
    process(&mut container).unwrap();

    assert_eq!(
        container.get_parameter(TYPES).unwrap(),
        Value::Array(php_array![
            "encrypted_string@person.contact" => ty("string", "person.contact"),
            "encrypted_text@person.contact" => ty("text", "person.contact"),
        ])
    );
    assert_eq!(
        argument(&container, 0),
        Value::Array(php_array![
            "person.contact" => Value::Array(php_array![
                "string" => "encrypted_string@person.contact",
                "text" => "encrypted_text@person.contact",
            ]),
        ])
    );
}

#[test]
fn testTheClassesOfTheColumnsOfEachRegisteredTypeAreKept() {
    let types = php_array!["speaker_contact" => ty("string", "person.contact")];
    let mut container = create_container(Some(types));
    add_class(
        &mut container,
        ".abstract.person",
        ENTITY,
        vec![
            tag("person.contact", "string"),
            tag("person.contact", "text"),
            tag("person.email", "text"),
        ],
    );
    add_class(
        &mut container,
        ".abstract.address",
        ADDRESS,
        vec![tag("person.contact", "text"), tag("person.contact", "text")],
    );
    process(&mut container).unwrap();

    // a configured type is not tied to the classes of its columns
    assert_eq!(
        container.get_parameter(CLASSES).unwrap(),
        Value::Array(php_array![
            "encrypted_text@person.contact" => Value::Array(php_array![fixture(ENTITY), fixture(ADDRESS)]),
            "encrypted_text@person.email" => Value::Array(php_array![fixture(ENTITY)]),
        ])
    );
}

#[test]
fn testAConfiguredTypeServesTheColumnsOfItsKeyAndType() {
    let types = php_array!["speaker_contact" => ty("string", "person.contact")];
    let mut container = create_container(Some(types));
    add_class(
        &mut container,
        ".abstract.person",
        ENTITY,
        vec![
            tag("person.contact", "string"),
            tag("person.contact", "text"),
        ],
    );
    process(&mut container).unwrap();

    assert_eq!(
        container.get_parameter(TYPES).unwrap(),
        Value::Array(php_array![
            "speaker_contact" => ty("string", "person.contact"),
            "encrypted_text@person.contact" => ty("text", "person.contact"),
        ])
    );
    assert_eq!(
        argument(&container, 0),
        Value::Array(php_array![
            "person.contact" => Value::Array(php_array![
                "string" => "speaker_contact",
                "text" => "encrypted_text@person.contact",
            ]),
        ])
    );
}

#[test]
fn testTheConfiguredTypesAreKnownToTheListenerWithoutAnyEncryptedColumn() {
    let types = php_array!["speaker_contact" => ty("string", "person.contact")];
    let mut container = create_container(Some(types));
    process(&mut container).unwrap();

    let names = Value::Array(php_array!["string" => "speaker_contact"]);
    assert_eq!(
        argument(&container, 0),
        Value::Array(php_array!["person.contact" => names])
    );
}

#[test]
fn testNoTypeIsAddedWithoutEncryptedColumns() {
    let mut container = create_container(Some(php_array![]));
    process(&mut container).unwrap();

    assert_eq!(
        container.get_parameter(TYPES).unwrap(),
        Value::Array(php_array![])
    );
    // the listener reports an encrypted column the container did not find
    assert!(container.has_definition(LISTENER));
}

#[test]
fn testAnEncryptedColumnNeedsAnEnvelopeEncrypter() {
    let mut container = create_container(None);
    add_class(
        &mut container,
        ".abstract.person",
        ENTITY,
        vec![tag("person.contact", "string")],
    );

    let message = format!(
        "The encrypted columns of \"{}\" need an envelope encrypter: configure \"key_management.store\", or set \"key_management.default_client\".",
        fixture(ENTITY)
    );
    assert_refused(&mut container, &message);
}

#[test]
fn testAConfiguredTypeCannotTakeTheNameOfAnotherOne() {
    let types = php_array!["encrypted_text@person.contact" => ty("string", "person.contact")];
    let mut container = create_container(Some(types));
    add_class(
        &mut container,
        ".abstract.person",
        ENTITY,
        vec![tag("person.contact", "text")],
    );

    assert_refused(
        &mut container,
        "The encrypted type \"encrypted_text@person.contact\" is configured to wrap the \"string\" type under the key \"person.contact\", but that name is the one given to the encrypted columns of type \"text\" under that key. Rename it.",
    );
}

/// The files that declare the classes are files of this crate here.
#[test]
fn testTheFilesOfTheMappedClassesAndOfTheirParentsAreTracked() {
    let file = |name: &str| {
        let file = format!("{}/tests/{name}", env!("CARGO_MANIFEST_DIR"));
        String::from_utf8(realpath(file.as_bytes()).unwrap()).unwrap()
    };
    let class = |short: &str, name: &str, attribute: &str| {
        let mut class = ClassMetadata::class(&fixture(short)).with_file(&file(name));
        class.attributes = vec![AttributeMetadata {
            class: format!("Doctrine\\ORM\\Mapping\\{attribute}"),
            arguments: PhpArray::new(),
        }];
        class
    };
    let mut registry = ClassRegistry::new();
    registry
        .add_class(class("PlainEntity", "main.rs", "Entity"))
        .add_class(
            class(ENTITY, "support.rs", "Entity")
                .with_parent(&fixture("EncryptedColumnsSuperclass")),
        )
        .add_class(class(
            "EncryptedColumnsSuperclass",
            "encrypted_column_test.rs",
            "MappedSuperclass",
        ))
        .add_class(ClassMetadata::class("Service").with_file(&file("data/fixtures.json")));

    let mut container = create_container(Some(php_array![]));
    container.set_class_registry(Arc::new(registry));
    for (id, class) in [
        ("plain", fixture("PlainEntity")),
        ("person", fixture(ENTITY)),
        ("service", "Service".to_owned()),
    ] {
        let definition = container.register(id, Some(&class)).unwrap();
        definition.set_autoconfigured(true);
    }
    process(&mut container).unwrap();

    let resources: Vec<Vec<u8>> = container
        .get_resources()
        .iter()
        .map(|resource| resource.to_string())
        .collect();
    for name in ["main.rs", "support.rs", "encrypted_column_test.rs"] {
        assert!(
            resources.contains(&file(name).into_bytes()),
            "{name}: {resources:?}"
        );
    }
    assert!(!resources.contains(&file("data/fixtures.json").into_bytes()));
}

#[test]
fn testNothingHappensWithoutTheListener() {
    let mut container = ContainerBuilder::new();
    container
        .set_parameter(TYPES, Value::Array(php_array![]))
        .unwrap();
    process(&mut container).unwrap();

    assert!(!container.has_parameter(CLASSES));
}

#[test]
fn testAnOmittedKeyNeedsAStoreEvenWithADefaultEncrypter() {
    let mut container = create_container(Some(php_array![]));
    add_class(
        &mut container,
        ".abstract.person",
        ENTITY,
        vec![tag(Value::Null, "string")],
    );

    assert_refused(&mut container, "omits its key and needs a data key store");
}

#[test]
fn testAutomaticColumnsConfigureTheEntityManagers() {
    let mut container = create_container(Some(php_array![]));
    container
        .register(
            "key_management.stored_envelope_encrypter",
            Some(StoredEnvelopeEncrypter::CLASS),
        )
        .unwrap();
    add_class(
        &mut container,
        ".abstract.person",
        ENTITY,
        vec![tag(Value::Null, "string")],
    );
    let manager = container
        .register("app.manager", Some("Doctrine\\ORM\\EntityManager"))
        .unwrap();
    manager.set_configurator("app_configure_manager");
    let managers = php_array!["default" => "app.manager"];
    container
        .set_parameter("doctrine.entity_managers", Value::Array(managers))
        .unwrap();
    process(&mut container).unwrap();

    let configurator = manager.configurator();
    let configurator = configurator.as_array().unwrap().values().next().unwrap();
    let id = Reference::from_value(configurator).unwrap().id();
    let definition = container.get_definition(id).unwrap();
    assert_eq!(definition.argument(1).unwrap(), Value::from("default"));
    let previous = definition.argument(2).unwrap();
    let previous = Definition::from_value(&previous).unwrap();
    assert_eq!(
        previous.arguments(),
        php_array![Value::from("app_configure_manager")]
    );
    assert!(!container.has_definition("key_management.doctrine_dbal.encrypted_types"));
    assert_eq!(argument(&container, 0), Value::Array(php_array![]));
    assert!(!argument(&container, 1).is_null());
    let cache = argument(&container, 2);
    assert_eq!(
        Reference::from_value(&cache).unwrap(),
        &Reference::with_behavior(
            "cache.key_management.encrypted_columns",
            InvalidBehavior::Null
        )
    );
}

const ENTITY_MANAGER: &str = "Doctrine\\ORM\\EntityManager";
const STORE: &str = "Symfony\\Component\\KeyManagement\\Test\\InMemoryDataKeyStore";
const TEST: &str = "Symfony\\Component\\KeyManagement\\Bridge\\DoctrineOrm\\Tests\\DependencyInjection\\RegisterEncryptedColumnsPassTest";
const AUTOMATIC: &str = "Automatic\\AutomaticRecord";

fn manager_of(value: &Value) -> Option<Arc<dyn EntityManagerInterface>> {
    Service::<Arc<dyn EntityManagerInterface>>::of(value).map(Arc::clone)
}

/// The classes of the compiled container of
/// `testTheCompiledConfiguratorPreservesThePreviousCallback`.
fn runtime_classes() -> ClassRegistry {
    let mut registry = ClassRegistry::new();
    register_run_time_classes(&mut registry);
    symfony_key_management::dependency_injection::register_classes(&mut registry);
    register_classes(&mut registry, manager_of);
    declare_class(&mut registry, STORE, &[], |_| {
        let store = InMemoryDataKeyStore::new(InMemoryDataKeyStoreOptions::default()).unwrap();
        Ok(store_value(Arc::new(store), |_| ()))
    });
    declare_class(&mut registry, ENTITY_MANAGER, &[], |arguments| {
        let listener =
            listener_of::<EncryptedColumnListener>(&argument_of(arguments, 0, "listener"));
        let events = EventManager::new();
        events.add_event_listener(&[LOAD_CLASS_METADATA], listener.unwrap());
        let connection = support::connection(DbalConfiguration::new());
        let configuration = support::configuration();
        let manager = EntityManager::create(connection, configuration, Some(Arc::new(events)));
        let manager: Arc<dyn EntityManagerInterface> = manager.unwrap();
        Ok(Service::new(ENTITY_MANAGER, manager).into_value())
    });
    registry.add_class(ClassMetadata::class(&fixture(AUTOMATIC)));
    // configureAutomaticManager(EntityManagerInterface $manager)
    registry.add_class(
        ClassMetadata::class(TEST).with_method(
            MethodMetadata::public("configureAutomaticManager")
                .with_static(true)
                .with_implementation(|arguments| {
                    let manager = manager_of(&argument_of(arguments, 0, "manager")).unwrap();
                    let driver = Driver {
                        parent: AttributeDriver::new(Vec::<String>::new(), true).unwrap(),
                        classes: vec![fixture(AUTOMATIC)],
                        cache_only: false,
                    };
                    manager
                        .get_configuration()
                        .set_metadata_driver_impl(Arc::new(driver));
                    Ok(Value::Null)
                }),
        ),
    );
    registry
}

#[test]
fn testTheCompiledConfiguratorPreservesThePreviousCallback() {
    let _turn = support::global_types();
    let mut container = create_container(Some(php_array![]));
    container.set_class_registry(Arc::new(runtime_classes()));
    let store = Definition::new(Some(STORE), php_array![]);
    container
        .register(
            "key_management.stored_envelope_encrypter",
            Some(StoredEnvelopeEncrypter::CLASS),
        )
        .unwrap()
        .set_arguments(php_array![store]);
    add_class(
        &mut container,
        ".abstract.person",
        AUTOMATIC,
        vec![tag(Value::Null, "string")],
    );
    container
        .register("app.manager", Some(ENTITY_MANAGER))
        .unwrap()
        .set_arguments(php_array![Reference::new(LISTENER)])
        .set_configurator(Value::Array(php_array![TEST, "configureAutomaticManager"]))
        .set_public(true);
    container
        .set_parameter(
            "doctrine.entity_managers",
            php_array!["default" => "app.manager"],
        )
        .unwrap();
    process(&mut container).unwrap();
    container.compile(false).unwrap();

    let container = shared(container);
    lock(&container).set_shared(Arc::downgrade(&container));
    let manager = lock(&container).get("app.manager", InvalidBehavior::Exception);
    let manager = manager_of(&manager.unwrap().unwrap()).unwrap();
    let connection = manager.get_connection();
    let name = support::metadata(&*manager, AUTOMATIC)
        .read()
        .get_type_of_field("first");
    let types = connection.get_configuration().get_type_provider();
    let ty = types.get(&name.unwrap()).unwrap();
    let platform = support::platform(connection);
    let written = ty
        .convert_to_database_value(&Value::from("a note"), platform)
        .unwrap();

    let bytes = written.to_php_string().unwrap();
    Envelope::from_bytes(bytes.as_bytes()).unwrap();
    let read = ty.convert_to_php_value(&written, platform).unwrap();
    assert_eq!(Value::from("a note"), read);
}
