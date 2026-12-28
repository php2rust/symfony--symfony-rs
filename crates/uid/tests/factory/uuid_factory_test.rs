//! Port of Symfony\Component\Uid\Tests\Factory\UuidFactoryTest.php.
//!
//! Upstream: symfony/uid Tests/Factory/UuidFactoryTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_rustfony_uid::factory::{UuidArg, UuidFactory, uuid_class};
use php2rs_rustfony_uid::{AbstractUid, Uuid, UuidClass};

const NAMESPACE: &str = "6f80c216-0492-4421-bd82-c10ab929ae84";

fn class(version: &str) -> UuidClass {
    uuid_class(version).unwrap_or_else(|e| panic!("{e:?}"))
}

/// `new UuidFactory(...$versions, $node, $namespace)`.
fn factory(versions: [&str; 4], node: Option<UuidArg>, namespace: Option<UuidArg>) -> UuidFactory {
    let [default, time, name, random] = versions.map(class);
    UuidFactory::new(default, time, name, random, node, namespace)
        .unwrap_or_else(|e| panic!("{e:?}"))
}

fn at(time: &str) -> DateTimeImmutable {
    DateTimeImmutable::new(time, None).unwrap_or_else(|e| panic!("{e:?}"))
}

fn named(factory: &UuidFactory, namespace: Option<UuidArg>, name: &str) -> Uuid {
    factory
        .name_based(namespace)
        .and_then(|f| f.create(name.as_bytes()))
        .unwrap_or_else(|e| panic!("{e:?}"))
}

fn timed(factory: &UuidFactory, node: Option<UuidArg>, time: Option<&str>) -> Uuid {
    let time = time.map(at);
    factory
        .time_based(node)
        .and_then(|f| f.create(time.as_ref()))
        .unwrap_or_else(|e| panic!("{e:?}"))
}

#[test]
fn testCreateNamedDefaultVersion() {
    let uuid = named(&UuidFactory::default(), Some(NAMESPACE.into()), "foo");
    assert_eq!(UuidClass::V5, uuid.class());

    let uuid = named(
        &factory(["6", "6", "3", "4"], None, None),
        Some(NAMESPACE.into()),
        "foo",
    );
    assert_eq!(UuidClass::V3, uuid.class());
}

#[test]
fn testCreateNamed() {
    let uuid_factory = UuidFactory::default();

    // Test custom namespace
    let uuid1 = named(&uuid_factory, Some(NAMESPACE.into()), "foo");
    assert_eq!(UuidClass::V5, uuid1.class());
    assert_eq!("d521ceb7-3e31-5954-b873-92992c697ab9", uuid1.to_string());

    // Test default namespace override
    let uuid2 = named(&uuid_factory, Some(Uuid::v4().into()), "foo");
    assert!(!uuid1.equals(Some(&uuid2)));

    // Test version override
    let nil = Uuid::new_of(UuidClass::Nil, None).unwrap_or_else(|e| panic!("{e:?}"));
    let uuid_factory = factory(
        ["6", "6", "3", "4"],
        Some(nil.into()),
        Some(NAMESPACE.into()),
    );
    let uuid3 = named(&uuid_factory, None, "foo");
    assert_eq!(UuidClass::V3, uuid3.class());
}

#[test]
fn testCreateTimedDefaultVersion() {
    assert_eq!(
        UuidClass::V7,
        timed(&UuidFactory::default(), None, None).class()
    );
    assert_eq!(
        UuidClass::V1,
        timed(&factory(["6", "1", "5", "4"], None, None), None, None).class()
    );
}

#[test]
#[expect(clippy::similar_names, reason = "the upstream test's names")]
fn testCreateTimed() {
    let uuid_factory = factory(["6", "6", "5", "4"], Some(NAMESPACE.into()), None);

    // Test custom timestamp
    let uuid1 = timed(&uuid_factory, None, Some("@1611076938.057800"));
    assert_eq!(UuidClass::V6, uuid1.class());
    let date = |uuid: &Uuid| {
        uuid.get_date_time()
            .unwrap_or_else(|| panic!("no getDateTime()"))
            .unwrap_or_else(|e| panic!("{e:?}"))
            .format("U.u")
    };
    assert_eq!("1611076938.057800", date(&uuid1));
    assert_eq!(Some("c10ab929ae84"), uuid1.get_node());

    // Test default node override
    let uuid2_factory = uuid_factory
        .time_based(Some("7c1ede70-3586-48ed-a984-23c8018d9174".into()))
        .unwrap_or_else(|e| panic!("{e:?}"));
    let create = |time: Option<&str>| {
        let time = time.map(at);
        uuid2_factory
            .create(time.as_ref())
            .unwrap_or_else(|e| panic!("{e:?}"))
            .to_string()
    };
    assert_eq!(
        "1eb5a7ae-17e1-62d0-a984-23c8018d9174",
        create(Some("@1611076938.057800"))
    );
    assert_eq!("23c8018d9174", &create(None)[24..]);
    // Test random clock_seq without time ('c984' has a variant uuid_create() never returns)
    let random_clock_seq = uuid_factory
        .time_based(Some("7c1ede70-3586-48ed-c984-23c8018d9174".into()))
        .and_then(|factory| factory.create(None))
        .unwrap_or_else(|e| panic!("{e:?}"))
        .to_string();
    assert_ne!("c984", &random_clock_seq[19..23]);

    // Test version override
    let uuid3 = timed(&factory(["6", "1", "5", "4"], None, None), None, None);
    assert_eq!(UuidClass::V1, uuid3.class());

    // Test negative timestamp and round
    let uuid4 = timed(&uuid_factory, None, Some("@-12219292800"));
    assert_eq!("-12219292800.000000", date(&uuid4));
}

#[test]
fn testInvalidCreateTimed() {
    let time = at("1582-10-14 23:59:59.999 UTC");
    let e = UuidFactory::default()
        .time_based(None)
        .and_then(|f| f.create(Some(&time)))
        .err()
        .unwrap_or_else(|| panic!("no exception"));

    assert!(e.is_a("Symfony\\Component\\Uid\\Exception\\InvalidArgumentException"));
    assert_eq!("The timestamp must be positive.", e.message());
}

#[test]
fn testCreateRandom() {
    let uuid = UuidFactory::default()
        .random_based()
        .create()
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(UuidClass::V4, uuid.class());
}

#[test]
fn testCreateNamedWithNamespacePredefinedKeyword() {
    let uuid = named(&UuidFactory::default(), Some("dns".into()), "symfony.com");
    assert_eq!("1002657d-3019-59b1-96dc-afc2a3e57c61", uuid.to_string());
}
