//! Port of Symfony\Component\Uid\Tests\Factory\UlidFactoryTest.php.
//!
//! Upstream: symfony/uid Tests/Factory/UlidFactoryTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_rustfony_uid::factory::UlidFactory;
use php2rs_rustfony_uid::{AbstractUid, Ulid};

fn at(time: &str) -> DateTimeImmutable {
    DateTimeImmutable::new(time, None).unwrap_or_else(|e| panic!("{e:?}"))
}

fn create(factory: UlidFactory, time: &str) -> Ulid {
    factory
        .create(Some(&at(time)))
        .unwrap_or_else(|e| panic!("{e:?}"))
}

fn date_of(ulid: &Ulid) -> String {
    ulid.get_date_time()
        .unwrap_or_else(|e| panic!("{e:?}"))
        .format("U.u")
}

#[test]
fn testCreate() {
    let factory = UlidFactory;

    factory.create(None).unwrap_or_else(|e| panic!("{e:?}"));

    let ulid1 = create(factory, "@999999.123000");
    assert_eq!("999999.123000", date_of(&ulid1));
    let ulid2 = create(factory, "@999999.123000");
    assert_eq!("999999.123000", date_of(&ulid2));

    assert!(!ulid1.equals(Some(&ulid2)));
    assert_eq!(-1, ulid1.compare(&ulid2));

    let ulid3 = create(factory, "@1234.162524");
    assert_eq!("1234.162000", date_of(&ulid3));
}

#[test]
fn testCreateWithInvalidTimestamp() {
    let e = UlidFactory
        .create(Some(&at("@-1000")))
        .err()
        .unwrap_or_else(|| panic!("no exception"));

    assert!(e.is_a("Symfony\\Component\\Uid\\Exception\\InvalidArgumentException"));
    assert_eq!("The timestamp must be positive.", e.message());
}
