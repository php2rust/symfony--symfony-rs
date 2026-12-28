//! Port of `EncryptedColumnListenerTest`.
//!
//! Upstream: symfony/doctrine-orm-key-management Tests/EventListener/EncryptedColumnListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::datetime::{
    DateTimeImmutable, Fields, date_default_timezone_get,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_doctrine_orm_key_management::Encrypted;
use php2rs_rustfony_doctrine_orm_key_management::event_listener::EncryptedColumnListener;
use php2rust_doctrine_dbal::types::{Type, TypeRegistry};
use php2rust_doctrine_dbal::{Configuration as DbalConfiguration, Connection};
use php2rust_doctrine_event_manager::{EventListenerRegistry as _, EventManager};
use php2rust_doctrine_orm::cache::pool::ArrayAdapter;
use php2rust_doctrine_orm::configuration::Configuration;
use php2rust_doctrine_orm::entity_manager::EntityManager;
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_orm::events;
use php2rust_doctrine_orm::run_now::run_now;
use php2rust_doctrine_orm::tools::schema_tool::SchemaTool;
use symfony_doctrine_dbal_key_management::EncryptedType;
use symfony_key_management::test::InMemoryKms;
use symfony_key_management::{Envelope, EnvelopeCrypter, EnvelopeEncrypter};

use crate::support::{
    self, assert_text, assert_throws, column, create_schema, entity, fetch_associative, find, get,
    get_object, metadata, save, set,
};

const ENTITY: &str = "EncryptedColumnsEntity";

/// The key, the type and the name of each encrypted type.
const TYPES: [(&str, &str, &str); 5] = [
    ("person.contact", "string", "key_management_test_contact"),
    ("person.contact", "text", "key_management_test_contact_text"),
    (
        "person.contact",
        "datetime_immutable",
        "key_management_test_contact_date",
    ),
    ("person.email", "string", "key_management_test_email"),
    ("person.address", "string", "key_management_test_address"),
];

struct Setup {
    connection: Arc<Connection>,
    config: Configuration,
}

impl Setup {
    /// `setUp()`, with a type registry for each test: tests run at the same
    /// time here.
    fn new() -> Self {
        let registry = Arc::new(TypeRegistry::new());
        let kms = Arc::new(InMemoryKms::new().unwrap());
        let envelopes: Arc<dyn EnvelopeCrypter> = Arc::new(EnvelopeEncrypter::new(kms));
        for (key, ty, name) in TYPES {
            let parent = registry.get(ty).unwrap();
            let encrypted = EncryptedType::new(parent, Arc::clone(&envelopes), key, None);
            let encrypted: Arc<dyn Type> = Arc::new(encrypted.unwrap());
            registry.register(name, encrypted).unwrap();
        }
        let mut dbal = DbalConfiguration::new();
        dbal.set_type_provider(registry);
        Self {
            connection: support::connection(dbal),
            config: support::configuration(),
        }
    }

    fn entity_manager(&self) -> Arc<dyn EntityManagerInterface> {
        self.entity_manager_with(&TYPES)
    }

    fn entity_manager_with(&self, types: &[(&str, &str, &str)]) -> Arc<dyn EntityManagerInterface> {
        let mut by_key = PhpArray::new();
        for (key, ty, name) in types {
            let mut names = by_key
                .get(&Key::from(*key))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            names.insert(*ty, Value::from(*name));
            by_key.insert(*key, Value::Array(names));
        }
        let event_manager = EventManager::new();
        event_manager.add_event_listener(
            &[events::LOAD_CLASS_METADATA],
            Arc::new(EncryptedColumnListener::new(by_key, None, None)),
        );
        self.manager(event_manager)
    }

    fn manager(&self, event_manager: EventManager) -> Arc<dyn EntityManagerInterface> {
        EntityManager::create(
            Arc::clone(&self.connection),
            self.config.clone(),
            Some(Arc::new(event_manager)),
        )
        .unwrap()
    }
}

fn type_of(manager: &dyn EntityManagerInterface, field: &str) -> String {
    metadata(manager, ENTITY)
        .read()
        .get_type_of_field(field)
        .unwrap()
}

#[test]
fn testAnEncryptedColumnTakesTheTypeOfItsKeyAndOfTheTypeItHadBefore() {
    let manager = Setup::new().entity_manager();

    for (field, ty) in [
        ("phone", "key_management_test_contact"),
        ("notes", "key_management_test_contact_text"),
        ("birthday", "key_management_test_contact_date"),
        // a column of a mapped superclass is encrypted in the entities
        // extending it
        ("email", "key_management_test_email"),
        // a column of an embeddable is encrypted in the entities embedding it
        ("address.street", "key_management_test_address"),
        ("name", "string"),
    ] {
        assert_eq!(type_of(&*manager, field), ty, "{field}");
    }
}

#[test]
fn testTheValuesAreEncryptedAtRestAndReadBack() {
    let setup = Setup::new();
    let manager = setup.entity_manager();
    create_schema(&manager, &[ENTITY]);

    let texts = [
        ("notes", "Prefers trains"),
        ("email", "ada@example.org"),
        ("phone", "+33 6 12 34 56 78"),
        ("name", "Ada"),
    ];
    let person = entity(ENTITY, &texts);
    let date = Fields {
        year: 1815,
        month: 12,
        day: 10,
        hour: 0,
        minute: 0,
        second: 0,
        microsecond: 0,
    };
    let birthday = DateTimeImmutable::from_fields(date, date_default_timezone_get()).object();
    set(&person, "birthday", birthday.clone());
    let street = Value::from("12 St James Square");
    set(&get_object(&person, "address"), "street", street);
    save(&*manager, &[&person]);
    manager.clear().unwrap();

    let row = fetch_associative(
        &setup.connection,
        "SELECT phone, notes, birthday, email, address_street, name FROM EncryptedColumnsEntity",
    );
    for name in ["phone", "notes", "birthday", "email", "address_street"] {
        let stored = column(&row, name).to_php_string().unwrap();
        assert!(Envelope::from_bytes(stored.as_bytes()).is_ok(), "{name}");
    }
    assert_text("Ada", column(&row, "name"));

    let person = find(&*manager, ENTITY);
    for (name, value) in texts {
        assert_text(value, &get(&person, name));
    }
    let read = get(&person, "birthday");
    assert_eq!(
        php2rs_compatibility_tools::value::ops::spaceship(&read, &birthday),
        0
    );
    let address = get_object(&person, "address");
    assert_text("12 St James Square", &get(&address, "street"));
}

#[test]
fn testTheSchemaToolsDeclareABinaryColumnAndFindNothingToUpdateAfterwards() {
    let setup = Setup::new();
    let manager = setup.entity_manager();
    let schema_tool = SchemaTool::new(&manager);
    let metadata = [metadata(&*manager, ENTITY)];

    let sql = schema_tool.get_create_schema_sql(&metadata).unwrap();
    assert!(
        sql.join("\n").contains("phone BLOB DEFAULT NULL"),
        "{sql:?}"
    );

    run_now(schema_tool.create_schema(&metadata)).unwrap();
    let sql = run_now(schema_tool.get_update_schema_sql(&metadata)).unwrap();
    assert_eq!(sql, Vec::<String>::new());
}

#[test]
fn testTheMetadataCacheKeepsTheEncryptedType() {
    let setup = Setup::new();
    let cache = Arc::new(ArrayAdapter::new());
    setup.config.set_metadata_cache(cache);
    metadata(&*setup.entity_manager(), ENTITY);

    let without_listener = setup.manager(EventManager::new());
    assert_eq!(
        type_of(&*without_listener, "phone"),
        "key_management_test_contact"
    );
}

#[test]
fn testThePropertyMustBeAColumn() {
    let class = support::fixture("EncryptedUnmappedPropertyEntity");
    let message = format!(
        "The property \"{class}::$secret\" has the \"{}\" attribute but is not a mapped column. Only the value of a column can be encrypted.",
        Encrypted::CLASS
    );
    let manager = Setup::new().entity_manager();
    assert_throws(
        "LogicException",
        &message,
        manager.get_class_metadata(&class),
    );
}

#[test]
fn testAColumnNeedsAnEncryptedTypeForItsKeyAndItsType() {
    let class = support::fixture(ENTITY);
    let message = format!(
        "No encrypted type is registered for the key \"person.contact\" and the \"text\" type of \"{class}::$notes\"."
    );
    let types: Vec<_> = TYPES.into_iter().filter(|ty| ty.1 != "text").collect();
    let manager = Setup::new().entity_manager_with(&types);
    assert_throws(
        "LogicException",
        &message,
        manager.get_class_metadata(&class),
    );
}
