//! Port of BlackHoleMetadataFactoryTest.php.
//!
//! Upstream: symfony/validator Tests/Mapping/Factory/BlackHoleMetadataFactoryTest.php

use php_value::Value;
use symfony_validator::exception::Class;
use symfony_validator::mapping::factory::{BlackHoleMetadataFactory, MetadataFactoryInterface};

#[test]
fn testGetMetadataForThrowsALogicException() {
    let result = BlackHoleMetadataFactory.get_metadata_for(&Value::string("foo"));
    assert!(matches!(result, Err(e) if e.class == Class::Logic));
}

#[test]
fn testHasMetadataForReturnsFalse() {
    assert!(!BlackHoleMetadataFactory.has_metadata_for(&Value::string("foo")));
}
