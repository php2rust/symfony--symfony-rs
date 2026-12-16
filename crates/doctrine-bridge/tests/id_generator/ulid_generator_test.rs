//! Port of Symfony\Bridge\Doctrine\Tests\IdGenerator\UlidGeneratorTest.
//!
//! Upstream: symfony/doctrine-bridge Tests/IdGenerator/UlidGeneratorTest.php

use std::sync::Arc;

use php_value::object::StdClass;
use php_value::{PhpArray, Value};
use php2rust_doctrine_orm::entity_manager::EntityManager;
use rstest::{fixture, rstest};
use symfony_doctrine_bridge::id_generator::{UlidFactoryInterface, UlidGenerator};
use symfony_uid::ulid::FORMAT_BASE_32;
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
    let ulid = generator.generate_id(&*em, &entity()).unwrap();
    assert!(Ulid::is_valid(ulid.to_base32().as_bytes(), FORMAT_BASE_32));
}

#[rstest]
fn testUlidFactory(em: Arc<EntityManager>) {
    let ulid = Ulid::new(Some(b"00000000000000000000000000")).unwrap();
    let generator = UlidGenerator::new(Some(Arc::new(StubFactory(ulid.clone()))));
    assert_eq!(ulid, generator.generate_id(&*em, &entity()).unwrap());
}
