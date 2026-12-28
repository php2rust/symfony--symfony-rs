//! Port of Symfony\Bridge\Doctrine\Tests\IdGenerator\UlidGeneratorTest.
//!
//! Upstream: symfony/doctrine-bridge Tests/IdGenerator/UlidGeneratorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_doctrine_bridge::id_generator::{UlidFactoryInterface, UlidGenerator};
use php2rust_doctrine_orm::entity_manager::EntityManager;
use rstest::{fixture, rstest};
use symfony_uid::ulid::FORMAT_BASE_32;
use symfony_uid::value::{Uid, UidValue};
use symfony_uid::{AbstractUid, Result, Ulid};

use crate::doctrine_test_helper::create_test_entity_manager;

/// `(new \ReflectionClass(EntityManager::class))->newInstanceWithoutConstructor()`.
#[fixture]
fn em() -> Arc<EntityManager> {
    create_test_entity_manager(None)
}

/// `new Entity()` (Doctrine's `#[Entity]` attribute class, upstream).
fn entity() -> Value {
    Value::new_object(StdClass::from_array(PhpArray::new()))
}

/// The `Ulid` of a generated id.
fn ulid_of(value: &Value) -> Ulid {
    match UidValue::of(value) {
        Some(Uid::Ulid(ulid)) => ulid,
        other => panic!("{other:?} is no Ulid"),
    }
}

/// `createStub(UlidFactory::class)` whose `create()` gives `ulid`.
struct StubFactory(Ulid);

impl UlidFactoryInterface for StubFactory {
    fn create(&self) -> Result<Ulid> {
        Ok(self.0.clone())
    }
}

#[rstest]
fn testUlidCanBeGenerated(em: Arc<EntityManager>) {
    let generator = UlidGenerator::new(None);
    let ulid = ulid_of(&generator.generate_id(&*em, &entity()).unwrap());
    assert!(Ulid::is_valid(ulid.to_base32().as_bytes(), FORMAT_BASE_32));
}

#[rstest]
fn testUlidFactory(em: Arc<EntityManager>) {
    let expected = Ulid::new(Some(b"00000000000000000000000000")).unwrap();
    let generator = UlidGenerator::new(Some(Arc::new(StubFactory(expected.clone()))));
    assert_eq!(
        expected,
        ulid_of(&generator.generate_id(&*em, &entity()).unwrap())
    );
}
