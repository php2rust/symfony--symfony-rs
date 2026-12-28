//! Port of `BlindIndexListenerTest`.
//!
//! Upstream: symfony/doctrine-orm-key-management Tests/EventListener/BlindIndexListenerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value, php_array};
use php2rs_rustfony_doctrine_orm_key_management::BlindIndexed;
use php2rs_rustfony_doctrine_orm_key_management::event_listener::{
    BlindIndexListener, BlindIndexLocator,
};
use php2rust_doctrine_dbal::Configuration;
use php2rust_doctrine_event_manager::{EventListenerRegistry as _, EventManager};
use php2rust_doctrine_orm::entity_manager::EntityManager;
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_orm::event::{ManagerEventArgs, ON_FLUSH_EVENT_ARGS};
use php2rust_doctrine_orm::events;
use php2rust_doctrine_orm::run_now::run_now;
use symfony_key_management::blind_index::{
    BlindIndex, BlindIndexInterface, CoveringProjectionInterface, Email, EmailDomain, Projection,
    Verbatim,
};
use symfony_key_management::test::InMemoryKms;
use symfony_key_management::{Ciphertext, DataKeyGeneratorInterface as _};

use crate::support::{
    self, assert_throws, column, create_schema, entity, fetch_associative, get, set,
};

struct Setup {
    manager: Arc<dyn EntityManagerInterface>,
    email: Arc<dyn BlindIndexInterface>,
    domain: Arc<dyn BlindIndexInterface>,
}

fn index(
    kms: &Arc<InMemoryKms>,
    wrapped_key: &Ciphertext,
    name: &str,
    projection: impl Into<Projection>,
) -> Arc<dyn BlindIndexInterface> {
    let kms = Arc::clone(kms);
    Arc::new(BlindIndex::new(kms, wrapped_key.clone(), name, projection, None).unwrap())
}

fn kms() -> (Arc<InMemoryKms>, Ciphertext) {
    let kms = Arc::new(InMemoryKms::new().unwrap());
    let wrapped_key = kms.generate_data_key(b"app", 32, b"").unwrap().wrapped;
    (kms, wrapped_key)
}

impl Setup {
    /// `setUp()`.
    fn new() -> Self {
        let (kms, wrapped_key) = kms();
        let email = index(&kms, &wrapped_key, "email", Email);
        let domain = index(&kms, &wrapped_key, "email-domain", EmailDomain);
        let locator = BlindIndexLocator::new([
            (
                "account-number",
                index(&kms, &wrapped_key, "account-number", Verbatim),
            ),
            ("email", Arc::clone(&email)),
            ("email-domain", Arc::clone(&domain)),
        ]);

        let event_manager = EventManager::new();
        event_manager.add_event_listener(
            &[events::ON_FLUSH],
            Arc::new(BlindIndexListener::new(Arc::new(locator))),
        );
        let manager: Arc<dyn EntityManagerInterface> = EntityManager::create(
            support::connection(Configuration::new()),
            support::configuration(),
            Some(Arc::new(event_manager)),
        )
        .unwrap();
        create_schema(
            &manager,
            &[
                "BlindIndexedEntity",
                "BlindIndexedNonNullableTargetEntity",
                "BlindIndexedNonStringEntity",
                "BlindIndexedUnknownSourceEntity",
                "BlindIndexedUnmappedTargetEntity",
                "PlainEntity",
            ],
        );
        Self {
            manager,
            email,
            domain,
        }
    }

    fn save(&self, entity: &php2rs_compatibility_tools::value::Object) {
        support::save(&*self.manager, &[entity]);
    }

    /// `persist($entity)` and `flush()`, which throws.
    #[track_caller]
    fn assert_refused(&self, entity: &php2rs_compatibility_tools::value::Object, message: &str) {
        self.manager.persist(entity).unwrap();
        assert_throws("LogicException", message, run_now(self.manager.flush()));
    }

    fn row(&self) -> PhpArray {
        fetch_associative(
            self.manager.get_connection(),
            "SELECT email, emailIndex, emailDomainIndex FROM BlindIndexedEntity",
        )
    }

    /// The row of an email address of a domain.
    fn expected(&self, email: &str, domain: &str) -> PhpArray {
        php_array![
            "email" => email,
            "emailIndex" => self.email.of(email.as_bytes()).unwrap(),
            "emailDomainIndex" => self.domain.of(domain.as_bytes()).unwrap(),
        ]
    }
}

/// `sprintf($format, $class, $attribute)` with the class of a fixture.
fn message(format: &str, short: &str) -> String {
    format
        .replace("{class}", &support::fixture(short))
        .replace("{attribute}", BlindIndexed::CLASS)
}

/// `$listener->onFlush(new OnFlushEventArgs($this->entityManager))`.
fn on_flush(listener: &BlindIndexListener, setup: &Setup) -> Result<(), Thrown> {
    let manager = Arc::clone(&setup.manager);
    listener.on_flush(&ManagerEventArgs::new(ON_FLUSH_EVENT_ARGS, manager))
}

#[test]
fn testTheTagsAreWrittenOnInsert() {
    let setup = Setup::new();
    let entity = entity("BlindIndexedEntity", &[("email", "Ada@Example.ORG")]);
    setup.save(&entity);

    let expected = setup.expected("Ada@Example.ORG", "example.org");
    for name in ["emailIndex", "emailDomainIndex"] {
        assert_eq!(get(&entity, name), *column(&expected, name));
    }
    assert_eq!(setup.row(), expected);
}

#[test]
fn testTheTagsAreWrittenWhateverTheOrderTheEntityIsFilledIn() {
    let setup = Setup::new();
    let entity = entity("BlindIndexedEntity", &[]);
    setup.manager.persist(&entity).unwrap();
    set(&entity, "email", Value::from("ada@example.org"));
    run_now(setup.manager.flush()).unwrap();

    assert_eq!(
        setup.row(),
        setup.expected("ada@example.org", "example.org")
    );
}

#[test]
fn testTheTagsFollowTheValueOnUpdate() {
    let setup = Setup::new();
    let entity = entity("BlindIndexedEntity", &[("email", "ada@example.org")]);
    setup.save(&entity);

    set(&entity, "email", Value::from("bob@example.com"));
    run_now(setup.manager.flush()).unwrap();

    assert_eq!(
        setup.row(),
        setup.expected("bob@example.com", "example.com")
    );
}

#[test]
fn testAChangeOnAnotherPropertyLeavesTheTagsAlone() {
    let setup = Setup::new();
    let entity = entity("BlindIndexedEntity", &[("email", "ada@example.org")]);
    setup.save(&entity);

    set(&entity, "name", Value::from("Ada"));
    run_now(setup.manager.flush()).unwrap();

    assert_eq!(
        setup.row(),
        setup.expected("ada@example.org", "example.org")
    );
}

#[test]
fn testTheTagIsRederivedOverWhateverThePropertyHeld() {
    let setup = Setup::new();
    setup.save(&entity(
        "BlindIndexedEntity",
        &[("email", "ada@example.org"), ("emailIndex", "stale")],
    ));

    assert_eq!(
        setup.row(),
        setup.expected("ada@example.org", "example.org")
    );
}

#[test]
fn testANullValueGivesNoTag() {
    let setup = Setup::new();
    setup.save(&entity("BlindIndexedEntity", &[]));

    assert_eq!(
        setup.row(),
        php_array![
            "email" => Value::Null,
            "emailIndex" => Value::Null,
            "emailDomainIndex" => Value::Null,
        ]
    );
}

#[test]
fn testAnEntityCarryingNoIndexIsLeftAlone() {
    let setup = Setup::new();
    setup.save(&entity("PlainEntity", &[("name", "Ada")]));

    let connection = setup.manager.get_connection();
    let name = support::fetch_one(connection, "SELECT name FROM PlainEntity");
    assert_eq!(name, Value::from("Ada"));
}

#[test]
fn testAnUnknownSourcePropertyIsRefused() {
    const CLASS: &str = "BlindIndexedUnknownSourceEntity";
    let message = message(
        "The property \"{class}::$mail\" is indexed by \"{class}::$emailIndex\", but no such property is declared on that entity.",
        CLASS,
    );
    Setup::new().assert_refused(&entity(CLASS, &[]), &message);
}

#[test]
fn testAValueThatIsNotAStringIsRefused() {
    const CLASS: &str = "BlindIndexedNonStringEntity";
    let entity = entity(CLASS, &[]);
    set(&entity, "accountNumber", Value::Int(42));

    let message = message(
        "The property \"{class}::$accountNumber\" holds a value of type \"int\", which \"{attribute}\" cannot index: a blind index is derived from a string.",
        CLASS,
    );
    Setup::new().assert_refused(&entity, &message);
}

#[test]
fn testATargetThatCannotHoldTheNullTagOfANullableSourceIsRefused() {
    const CLASS: &str = "BlindIndexedNonNullableTargetEntity";
    let message = message(
        "The property \"{class}::$email\" may be null, but \"{class}::$emailIndex\", which indexes it, does not accept null: declare it nullable.",
        CLASS,
    );
    Setup::new().assert_refused(&entity(CLASS, &[]), &message);
}

#[test]
fn testATargetThatIsNotAMappedColumnIsRefused() {
    const CLASS: &str = "BlindIndexedUnmappedTargetEntity";
    let message = message(
        "The property \"{class}::$emailIndex\" carries \"{attribute}\" but is not a mapped column, so the tag it holds would never be persisted.",
        CLASS,
    );
    Setup::new().assert_refused(&entity(CLASS, &[("email", "ada@example.org")]), &message);
}

/// `[$value, strrev($value)]`.
#[derive(Debug)]
struct Reversed;

impl CoveringProjectionInterface for Reversed {
    fn class(&self) -> &'static str {
        "Reversed"
    }

    fn cover(&self, value: &[u8]) -> Vec<PhpString> {
        let reversed: Vec<u8> = value.iter().rev().copied().collect();
        vec![value.into(), reversed.into()]
    }
}

/// The listener fills one column, so an index that covers several forms of
/// a value is not for it.
#[test]
fn testAnIndexCoveringSeveralFormsIsRefused() {
    let setup = Setup::new();
    let (kms, wrapped_key) = kms();
    let projection: Arc<dyn CoveringProjectionInterface> = Arc::new(Reversed);
    let listener = BlindIndexListener::new(Arc::new(BlindIndexLocator::new([
        ("email", index(&kms, &wrapped_key, "email", projection)),
        (
            "email-domain",
            index(&kms, &wrapped_key, "email-domain", EmailDomain),
        ),
    ])));
    setup
        .manager
        .persist(&entity(
            "BlindIndexedEntity",
            &[("email", "ada@example.org")],
        ))
        .unwrap();

    assert_throws(
        "LogicException",
        "covers several forms of a value, which \"Symfony\\Component\\KeyManagement\\BlindIndex::of()\" cannot answer with one tag: read them with \"allOf()\"",
        on_flush(&listener, &setup),
    );
}

#[test]
fn testAnIndexThatIsNotRegisteredIsRefused() {
    let setup = Setup::new();
    let listener = BlindIndexListener::new(Arc::new(BlindIndexLocator::default()));
    setup
        .manager
        .persist(&entity(
            "BlindIndexedEntity",
            &[("email", "ada@example.org")],
        ))
        .unwrap();

    let message = message(
        "No blind index named \"email\" is registered, as \"{class}::$emailIndex\" requires.",
        "BlindIndexedEntity",
    );
    assert_throws("LogicException", &message, on_flush(&listener, &setup));
}
