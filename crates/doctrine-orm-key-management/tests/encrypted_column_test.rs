//! Port of `EncryptedColumnTest`: an encrypted type and its data key store
//! on one connection.
//!
//! Upstream: symfony/doctrine-orm-key-management Tests/EncryptedColumnTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rust_doctrine_dbal::schema::AbstractSchemaManager as _;
use php2rust_doctrine_dbal::types::{StringType, Type, TypeRegistry};
use php2rust_doctrine_dbal::{Configuration as DbalConfiguration, Connection};
use php2rust_doctrine_orm::configuration::Configuration;
use php2rust_doctrine_orm::entity_manager::EntityManager;
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_orm::run_now::run_now;
use symfony_doctrine_dbal_key_management::{DataKeyStore, DataKeyStoreOptions, EncryptedType};
use symfony_key_management::StoredEnvelopeEncrypter;
use symfony_key_management::container::KmsLocator;
use symfony_key_management::kms::KmsInterface;
use symfony_key_management::test::InMemoryKms;

use crate::support::{self, assert_text, create_schema, entity, fetch_one, save};

/// `EncryptedColumnEntity::TYPE`.
const TYPE: &str = "key_management_test_encrypted";

struct Setup {
    connection: Arc<Connection>,
    config: Configuration,
    kms: Arc<dyn KmsInterface>,
}

impl Setup {
    /// `setUp()`.
    fn new() -> Self {
        let registry = Arc::new(TypeRegistry::new());
        let mut dbal = DbalConfiguration::new();
        dbal.set_type_provider(Arc::clone(&registry) as Arc<_>);
        let setup = Self {
            connection: support::connection(dbal),
            config: support::configuration(),
            kms: Arc::new(InMemoryKms::new().unwrap()),
        };
        registry.register(TYPE, setup.encrypted_type()).unwrap();
        create_schema(&setup.manager(), &["EncryptedColumnEntity"]);
        setup
    }

    fn manager(&self) -> Arc<dyn EntityManagerInterface> {
        EntityManager::create(Arc::clone(&self.connection), self.config.clone(), None).unwrap()
    }

    /// `new EncryptedType(new StringType(), new StoredEnvelopeEncrypter($this->store()), 'user.email')`.
    fn encrypted_type(&self) -> Arc<dyn Type> {
        let envelopes = StoredEnvelopeEncrypter::new(Arc::new(self.store()), None);
        let encrypted = EncryptedType::new(
            Arc::new(StringType),
            Arc::new(envelopes),
            "user.email",
            None,
        );
        Arc::new(encrypted.unwrap())
    }

    fn store(&self) -> DataKeyStore {
        let store = DataKeyStore::new(
            Arc::clone(&self.connection),
            Arc::new(KmsLocator::new([("default", Arc::clone(&self.kms))])),
            "default",
            "app",
            ["secret"],
            DataKeyStoreOptions::default(),
        )
        .unwrap();
        let exists = run_now(async {
            let manager = self.connection.create_schema_manager().await.unwrap();
            Ok(manager
                .tables_exist(&[DataKeyStore::DEFAULT_TABLE])
                .await
                .unwrap())
        });
        if !exists.unwrap() {
            store.create_table().unwrap();
        }
        store
    }

    fn key_rows(&self) -> Value {
        let table = DataKeyStore::DEFAULT_TABLE;
        fetch_one(&self.connection, &format!("SELECT COUNT(*) FROM {table}"))
    }
}

/// Such a flush rolls the key row back together with the column it was
/// inserted with.
#[test]
fn testAColumnWrittenAfterAFailedFlushIsReadableElsewhere() {
    let setup = Setup::new();
    let user = |username, email| {
        entity(
            "EncryptedColumnEntity",
            &[("username", username), ("email", email)],
        )
    };

    let manager = setup.manager();
    manager.persist(&user("jane", "jane@example.com")).unwrap();
    manager
        .persist(&user("jane", "duplicate@example.com"))
        .unwrap();
    let e = run_now(manager.flush()).unwrap_err();
    assert_eq!(
        e.class,
        "Doctrine\\DBAL\\Exception\\UniqueConstraintViolationException"
    );
    assert_eq!(setup.key_rows(), Value::Int(0));

    let manager = setup.manager();
    save(&*manager, &[&user("john", "john@example.com")]);

    let stored = fetch_one(&setup.connection, "SELECT email FROM EncryptedColumnEntity");
    let platform = support::platform(&setup.connection);
    let elsewhere = setup.encrypted_type();
    assert_text(
        "john@example.com",
        &elsewhere.convert_to_php_value(&stored, platform).unwrap(),
    );
    assert_eq!(setup.key_rows(), Value::Int(1));
}
