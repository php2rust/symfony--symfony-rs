//! Port of Symfony\Component\Uid\Tests\Factory\MockUuidFactoryTest.php.
//!
//! Upstream: symfony/uid Tests/Factory/MockUuidFactoryTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_rustfony_uid::factory::{MockUuidFactory, MockValue};
use php2rs_rustfony_uid::uuid::Static;
use php2rs_rustfony_uid::{Error, Uuid, UuidClass};
use rstest::rstest;

const UUID1: &str = "6ba7b810-9dad-11d1-80b4-00c04fd430c8";
const UUID3: &str = "6ba7b810-9dad-31d1-80b4-00c04fd430c8";
const UUID4: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c8";
const UUID5: &str = "6ba7b810-9dad-51d1-80b4-00c04fd430c8";
const UUID6: &str = "6ba7b810-9dad-61d1-80b4-00c04fd430c8";
const UUID7: &str = "6ba7b810-9dad-71d1-80b4-00c04fd430c8";
const UUID8: &str = "6ba7b810-9dad-81d1-80b4-00c04fd430c8";

/// `$class::fromString($uuid)`.
fn from(class: UuidClass, uuid: &str) -> Uuid {
    Uuid::from_string_as(Static::Class(class), uuid.as_bytes()).unwrap_or_else(|e| panic!("{e:?}"))
}

fn objects() -> Vec<Uuid> {
    vec![
        from(UuidClass::V1, UUID1),
        from(UuidClass::V3, UUID3),
        from(UuidClass::V4, UUID4),
        from(UuidClass::V5, UUID5),
        from(UuidClass::V6, UUID6),
        from(UuidClass::V7, UUID7),
        from(UuidClass::V8, UUID8),
    ]
}

fn strings() -> Vec<MockValue> {
    [UUID1, UUID3, UUID4, UUID5, UUID6, UUID7, UUID8]
        .map(MockValue::from)
        .to_vec()
}

fn mixed() -> Vec<MockValue> {
    let o = objects();
    let s = strings();
    vec![
        o[0].clone().into(),
        s[1].clone(),
        o[2].clone().into(),
        s[3].clone(),
        o[4].clone().into(),
        s[5].clone(),
        o[6].clone().into(),
    ]
}

fn mock(values: Vec<MockValue>) -> MockUuidFactory {
    MockUuidFactory::new(values, None, None)
}

fn assert_error(result: Result<Uuid, Error>, class: &str, message: &str) {
    match result {
        Err(e) => {
            assert!(e.is_a(class), "{e:?} is a {class}");
            assert!(
                e.message().contains(message),
                "{:?} contains {message:?}",
                e.message()
            );
        }
        Ok(uuid) => panic!("expected {class}, got {uuid:?}"),
    }
}

const INVALID_ARGUMENT: &str = "Symfony\\Component\\Uid\\Exception\\InvalidArgumentException";
const LOGIC: &str = "Symfony\\Component\\Uid\\Exception\\LogicException";

#[rstest]
#[case::object_sequence(objects().into_iter().map(MockValue::from).collect())]
#[case::string_sequence(strings())]
#[case::mixed_sequence(mixed())]
fn testCreate(#[case] sequence: Vec<MockValue>) {
    let factory = mock(sequence);
    let created: Vec<Option<Uuid>> = objects().iter().map(|_| factory.create().ok()).collect();

    assert_eq!(objects().into_iter().map(Some).collect::<Vec<_>>(), created);
}

#[test]
fn testCreateThrowsExceptionOnInvalidUuidType() {
    let factory = mock(vec![MockValue::Other("int".to_owned())]);

    assert_error(
        factory.create(),
        INVALID_ARGUMENT,
        "Next UUID in sequence is not a valid UUID string or object: \"int\" given.",
    );
}

#[test]
fn testCreateThrowsExceptionWhenSequenceIsEmpty() {
    let factory = mock(vec![from(UuidClass::V1, UUID1).into(), UUID3.into()]);

    assert!(factory.create().is_ok());
    assert!(factory.create().is_ok());

    assert_error(factory.create(), LOGIC, "No more UUIDs in sequence");
}

#[test]
fn testRandomBasedReturnsUuidV4FromSequence() {
    let uuid1 = from(UuidClass::V4, "6ba7b810-9dad-41d1-80b4-00c04fd430c8");
    let uuid2 = from(UuidClass::V4, "9d235ae3-a819-41e3-9216-7858734f543d");
    let uuid3 = "3d813cbb-47fb-4f2e-8c1a-6b5f9e8f1e3b";
    let factory = mock(vec![
        uuid1.clone().into(),
        uuid2.clone().into(),
        uuid3.into(),
    ]);
    let random_factory = factory.random_based();

    assert_eq!(Some(uuid1), random_factory.create().ok());
    assert_eq!(Some(uuid2), random_factory.create().ok());
    assert_eq!(
        Some(from(UuidClass::V4, uuid3)),
        random_factory.create().ok()
    );
}

#[test]
fn testRandomBasedThrowsExceptionWhenSequenceIsEmpty() {
    let factory = mock(vec![
        from(UuidClass::V4, "6ba7b810-9dad-41d1-80b4-00c04fd430c8").into(),
        "3d813cbb-47fb-4f2e-8c1a-6b5f9e8f1e3b".into(),
    ]);
    let random_factory = factory.random_based();

    assert!(random_factory.create().is_ok());
    assert!(random_factory.create().is_ok());

    assert_error(random_factory.create(), LOGIC, "No more UUIDs in sequence");
}

#[test]
fn testRandomBasedThrowsExceptionOnInvalidType() {
    let factory = mock(vec![
        from(UuidClass::V5, "6ba7b810-9dad-51d1-80b4-00c04fd430c8").into(),
    ]);

    assert_error(
        factory.random_based().create(),
        INVALID_ARGUMENT,
        "Next UUID in sequence is not a UuidV4: \"Symfony\\Component\\Uid\\UuidV5\" given.",
    );
}

#[test]
fn testTimeBasedReturnsUuidFromSequence() {
    let uuid1 = from(UuidClass::V1, "6ba7b810-9dad-11d1-80b4-00c04fd430c8");
    let uuid2 = from(UuidClass::V6, "9d235ae3-a819-61e3-9216-7858734f543d");
    let uuid3 = from(UuidClass::V7, "3d813cbb-47fb-71e2-8c1a-6b5f9e8f1e3b");
    let uuid4 = "3d813cbb-47fb-11e2-8c1a-6b5f9e8f1e3b";
    let factory = mock(vec![
        uuid1.clone().into(),
        uuid2.clone().into(),
        uuid3.clone().into(),
        uuid4.into(),
    ]);
    let time_factory = factory.time_based(None).unwrap_or_else(|e| panic!("{e:?}"));

    assert_eq!(Some(uuid1), time_factory.create(None).ok());
    assert_eq!(Some(uuid2), time_factory.create(None).ok());
    assert_eq!(Some(uuid3), time_factory.create(None).ok());
    assert_eq!(
        Some(from(UuidClass::V1, uuid4)),
        time_factory.create(None).ok()
    );
}

#[test]
fn testTimeBasedThrowsExceptionWhenSequenceIsEmpty() {
    let factory = mock(vec![
        from(UuidClass::V1, "6ba7b810-9dad-11d1-80b4-00c04fd430c8").into(),
        "3d813cbb-47fb-11e2-8c1a-6b5f9e8f1e3b".into(),
    ]);
    let time_factory = factory.time_based(None).unwrap_or_else(|e| panic!("{e:?}"));

    assert!(time_factory.create(None).is_ok());
    assert!(time_factory.create(None).is_ok());

    assert_error(
        time_factory.create(None),
        LOGIC,
        "No more UUIDs in sequence",
    );
}

#[test]
fn testTimeBasedThrowsExceptionOnInvalidType() {
    let factory = mock(vec![
        from(UuidClass::V4, "6ba7b810-9dad-41d1-80b4-00c04fd430c8").into(),
    ]);
    let time_factory = factory.time_based(None).unwrap_or_else(|e| panic!("{e:?}"));

    assert_error(
        time_factory.create(None),
        INVALID_ARGUMENT,
        "Next UUID in sequence is not a Uuid and TimeBasedUidInterface: \"Symfony\\Component\\Uid\\UuidV4\" given.",
    );
}

#[test]
fn testTimeBasedAcceptsMatchingTime() {
    let uuid = from(UuidClass::V1, "6ba7b810-9dad-11d1-80b4-00c04fd430c8");
    let factory = mock(vec![uuid.clone().into(), uuid.clone().into()]);
    let time_factory = factory.time_based(None).unwrap_or_else(|e| panic!("{e:?}"));
    let time = uuid
        .get_date_time()
        .unwrap_or_else(|| panic!("no getDateTime()"))
        .unwrap_or_else(|e| panic!("{e:?}"));

    assert_eq!(Some(uuid.clone()), time_factory.create(Some(&time)).ok());
    // \DateTime::createFromInterface(): the same instant
    let mutable = time;
    assert_eq!(Some(uuid), time_factory.create(Some(&mutable)).ok());
}

#[test]
fn testTimeBasedThrowsExceptionOnMismatchedTime() {
    let factory = mock(vec![
        from(UuidClass::V1, "6ba7b810-9dad-11d1-80b4-00c04fd430c8").into(),
    ]);
    let time_factory = factory.time_based(None).unwrap_or_else(|e| panic!("{e:?}"));

    let wrong_time = DateTimeImmutable::now();

    assert_error(
        time_factory.create(Some(&wrong_time)),
        INVALID_ARGUMENT,
        "Next UUID in sequence does not match the expected time:",
    );
}

fn name_based(factory: &MockUuidFactory, namespace: &str, name: &str) -> Result<Uuid, Error> {
    factory
        .name_based(Some(namespace.into()))?
        .create(name.as_bytes())
}

#[test]
fn testNameBasedReturnsUuidFromSequence() {
    let uuid1 = from(UuidClass::V5, "4be0643f-1d98-573b-97cd-ca98a65347dd");
    let uuid2 = from(UuidClass::V3, "45a113ac-c7f2-30b0-90a5-a399ab912716");
    let factory = mock(vec![uuid1.clone().into(), uuid2.clone().into()]);

    assert_eq!(Some(uuid1), name_based(&factory, "dns", "test").ok());
    assert_eq!(Some(uuid2), name_based(&factory, "dns", "test").ok());
}

#[test]
fn testNameBasedThrowsExceptionOnNullNamespace() {
    let factory = mock(vec![
        from(UuidClass::V5, "4be0643f-1d98-573b-97cd-ca98a65347dd").into(),
    ]);

    assert_error(
        factory.name_based(None).and_then(|f| f.create(b"test")),
        LOGIC,
        "A namespace should be defined when using \"Symfony\\Component\\Uid\\Factory\\MockUuidFactory::nameBased()\".",
    );
}

#[test]
fn testNameBasedThrowsExceptionWhenSequenceIsEmpty() {
    let factory = mock(vec![
        from(UuidClass::V5, "4be0643f-1d98-573b-97cd-ca98a65347dd").into(),
        from(UuidClass::V3, "45a113ac-c7f2-30b0-90a5-a399ab912716").into(),
    ]);

    assert!(name_based(&factory, "dns", "test").is_ok());
    assert!(name_based(&factory, "dns", "test").is_ok());
    assert_error(
        name_based(&factory, "dns", "test"),
        LOGIC,
        "No more UUIDs in sequence",
    );
}

#[test]
fn testNameBasedThrowsExceptionOnInvalidType() {
    let factory = mock(vec![
        from(UuidClass::V7, "4be0643f-1d98-773b-97cd-ca98a65347dd").into(),
    ]);

    assert_error(
        name_based(&factory, "dns", "test"),
        INVALID_ARGUMENT,
        "Next UUID in sequence is not a UuidV5 or UuidV3: \"Symfony\\Component\\Uid\\UuidV7\".",
    );
}

#[test]
fn testNameBasedThrowsExceptionOnMismatchedNamespace() {
    let factory = mock(vec![
        from(UuidClass::V5, "4be0643f-1d98-573b-97cd-ca98a65347dd").into(),
    ]);

    assert_error(
        name_based(&factory, "url", "test"),
        INVALID_ARGUMENT,
        "Next UUID in sequence does not match the expected named UUID: \"4be0643f-1d98-573b-97cd-ca98a65347dd\" != \"da5b8893-d6ca-5c1c-9a9c-91f40a2a3649\".",
    );
}

#[test]
fn testNameBasedThrowsExceptionOnMismatchedName() {
    let factory = mock(vec![
        from(UuidClass::V5, "4be0643f-1d98-573b-97cd-ca98a65347dd").into(),
    ]);

    assert_error(
        name_based(&factory, "dns", "different-name"),
        INVALID_ARGUMENT,
        "Next UUID in sequence does not match the expected named UUID: \"4be0643f-1d98-573b-97cd-ca98a65347dd\" != \"c24b99f4-536e-589d-83e7-dd6ca9eef390\".",
    );
}
