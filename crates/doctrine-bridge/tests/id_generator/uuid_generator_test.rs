//! Port of Symfony\Bridge\Doctrine\Tests\IdGenerator\UuidGeneratorTest,
//! with its `Entity` fixture class.
//!
//! Upstream: symfony/doctrine-bridge Tests/IdGenerator/UuidGeneratorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_doctrine_bridge::id_generator::{
    self, UuidFactoryInterface, UuidGenerator, uuid_generator,
};
use php2rust_doctrine_orm::entity_manager::EntityManager;
use php2rust_doctrine_orm::id::{AbstractIdGenerator as _, IdGenerator};
use php2rust_doctrine_orm::mapping::ClassMetadata;
use rstest::{fixture, rstest};
use symfony_uid::factory::{
    MockUuidFactory, NameBasedUuidFactory, RandomBasedUuidFactory, TimeBasedUuidFactory, UuidArg,
    UuidFactory,
};
use symfony_uid::uuid::NAMESPACE_OID;
use symfony_uid::value::{Uid, UidValue};
use symfony_uid::{Uuid, UuidClass};

use crate::doctrine_test_helper::create_test_entity_manager;

/// `class Entity`: `public $prop1 = 1; public $prop2 = 2;`,
/// `prop1()` gives 3 and `getProp4()` gives 4.
#[derive(Debug)]
struct Entity;

impl PhpObject for Entity {
    fn class(&self) -> &'static str {
        "Symfony\\Bridge\\Doctrine\\Tests\\IdGenerator\\Entity"
    }

    fn properties(&self) -> PhpArray {
        php_array!["prop1" => 1_i64, "prop2" => 2_i64]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "prop1" => Some(Ok(Value::Int(3))),
            "getprop4" => Some(Ok(Value::Int(4))),
            _ => None,
        }
    }
}

/// `(new \ReflectionClass(EntityManager::class))->newInstanceWithoutConstructor()`.
#[fixture]
fn em() -> Arc<EntityManager> {
    create_test_entity_manager(None)
}

fn entity() -> Value {
    Value::new_object(Entity)
}

/// `createStub(UuidFactory::class)` whose `create()` gives `uuid`; the
/// other methods are those of a default factory (the test calls none).
struct StubFactory(Uuid);

impl UuidFactoryInterface for StubFactory {
    fn create(&self) -> symfony_uid::Result<Uuid> {
        Ok(self.0.clone())
    }

    fn random_based(&self) -> RandomBasedUuidFactory {
        UuidFactory::default().random_based()
    }

    fn time_based(&self, node: Option<UuidArg>) -> symfony_uid::Result<TimeBasedUuidFactory> {
        UuidFactory::default().time_based(node)
    }

    fn name_based(&self, namespace: Option<UuidArg>) -> symfony_uid::Result<NameBasedUuidFactory> {
        UuidFactory::default().name_based(namespace)
    }
}

/// The `Uuid` of a generated id.
fn uuid_of(value: &Value) -> Uuid {
    match UidValue::of(value) {
        Some(Uid::Uuid(uuid)) => uuid,
        other => panic!("{other:?} is no Uuid"),
    }
}

/// `Uuid::v5(new Uuid(Uuid::NAMESPACE_OID), $name)`.
fn oid_v5(name: &str) -> Uuid {
    Uuid::v5(
        &Uuid::from_string(NAMESPACE_OID.as_bytes()).unwrap(),
        name.as_bytes(),
    )
}

fn oid() -> UuidArg {
    UuidArg::String(NAMESPACE_OID.to_owned())
}

#[rstest]
fn testUuidCanBeGenerated(em: Arc<EntityManager>) {
    let generator = UuidGenerator::new(None);
    let uuid = uuid_of(&generator.generate_id(&*em, &entity()).unwrap());
    assert!(uuid.instance_of("Symfony\\Component\\Uid\\Uuid"));
}

#[rstest]
fn testCustomUuidfactory(em: Arc<EntityManager>) {
    let expected = Uuid::v4();
    let generator = UuidGenerator::new(Some(Arc::new(StubFactory(expected.clone()))));
    assert_eq!(
        expected,
        uuid_of(&generator.generate_id(&*em, &entity()).unwrap())
    );
}

/// What `testUuidfactory()` asserts of one generated id.
enum Expect {
    /// `assertInstanceOf($class, $id)`.
    InstanceOf(&'static str),
    /// `assertEquals(Uuid::v5(new Uuid(Uuid::NAMESPACE_OID), $name), $id)`.
    OidV5(&'static str),
}

const TIME_BASED: &str = "Symfony\\Component\\Uid\\TimeBasedUidInterface";

/// `new UuidGenerator()`.
fn default_generator() -> UuidGenerator {
    UuidGenerator::new(None)
}

/// `new UuidGenerator(new UuidFactory(6, 6, 5, 5, null, Uuid::NAMESPACE_OID))`.
fn oid_generator() -> UuidGenerator {
    let factory = UuidFactory::new(
        UuidClass::V6,
        UuidClass::V6,
        UuidClass::V5,
        UuidClass::V5,
        None,
        Some(oid()),
    )
    .unwrap();
    UuidGenerator::new(Some(Arc::new(factory)))
}

#[rstest]
#[case::default(default_generator, Expect::InstanceOf(TIME_BASED))]
#[case::random_based(
    || default_generator().random_based(),
    Expect::InstanceOf("Symfony\\Component\\Uid\\UuidV4")
)]
#[case::time_based(
    || default_generator().random_based().time_based(None).unwrap(),
    Expect::InstanceOf(TIME_BASED)
)]
#[case::name_based_prop1(
    || default_generator().name_based("prop1", Some(oid())).unwrap(),
    Expect::OidV5("3")
)]
#[case::name_based_prop2(
    || default_generator().name_based("prop2", Some(oid())).unwrap(),
    Expect::OidV5("2")
)]
#[case::name_based_get_prop4(
    || default_generator().name_based("getProp4", Some(oid())).unwrap(),
    Expect::OidV5("4")
)]
#[case::factory_namespace(
    || oid_generator().name_based("prop1", None).unwrap(),
    Expect::OidV5("3")
)]
fn testUuidfactory(
    em: Arc<EntityManager>,
    #[case] generator: fn() -> UuidGenerator,
    #[case] expect: Expect,
) {
    let uuid = uuid_of(&generator().generate_id(&*em, &entity()).unwrap());
    match expect {
        Expect::InstanceOf(class) => assert!(uuid.instance_of(class), "{uuid:?} is no {class}"),
        Expect::OidV5(name) => assert_eq!(oid_v5(name), uuid),
    }
}

/// `serialize(new UuidGenerator(new UuidFactory(4, 6, 3)))` in PHP; `~` is a
/// NUL byte.
const SERIALIZED: &str = include_str!("../data/uuid_generator.txt");

/// A generator whose classes are not the default ones.
fn version_4_generator() -> UuidGenerator {
    let [v4, v6, v3] = [UuidClass::V4, UuidClass::V6, UuidClass::V3];
    let factory = UuidFactory::new(v4, v6, v3, v4, None, None).unwrap();
    UuidGenerator::new(Some(Arc::new(factory)))
}

#[test]
fn the_generator_has_the_serialized_properties_of_php() {
    let properties = version_4_generator().serialized_properties().unwrap();
    let object = Value::new_object(GenericObject::new(uuid_generator::CLASS, properties));

    let serialized = serialize(&object).to_string_lossy().replace('\0', "~");

    assert_eq!(serialized, SERIALIZED.trim_end());
}

/// A metadata cache of the ORM has the generator with the metadata.
#[rstest]
fn the_metadata_cache_keeps_the_factory(em: Arc<EntityManager>) {
    id_generator::register();
    let metadata = ClassMetadata::new("App\\Coupon", None, None);
    metadata.write().set_id_generator(IdGenerator::custom(
        uuid_generator::CLASS,
        Arc::new(version_4_generator()),
    ));

    let restored = ClassMetadata::unserialize(metadata.serialize().as_bytes()).unwrap();

    let generator = restored.read().id_generator.clone().unwrap();
    let uuid = generator.custom_instance().unwrap().generate_id(&*em, None);
    assert!(uuid_of(&uuid.unwrap()).instance_of("Symfony\\Component\\Uid\\UuidV4"));
}

/// The sequence of a mock is not written, so a cache must not save it.
#[test]
fn a_generator_with_a_mock_is_not_serialized() {
    let generator = UuidGenerator::new(Some(Arc::new(MockUuidFactory::new([], None, None))));

    assert!(generator.serialized_properties().is_none());
}
