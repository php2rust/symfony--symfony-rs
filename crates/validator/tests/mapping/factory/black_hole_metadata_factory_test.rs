//! Port of BlackHoleMetadataFactoryTest.php.
//!
//! Upstream: symfony/validator Tests/Mapping/Factory/BlackHoleMetadataFactoryTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::exception::Class;
use php2rs_rustfony_validator::mapping::factory::{
    BlackHoleMetadataFactory, MetadataFactoryInterface,
};

#[test]
fn testGetMetadataForThrowsALogicException() {
    let result = BlackHoleMetadataFactory.get_metadata_for(&Value::string("foo"));
    assert!(matches!(result, Err(e) if e.class == Class::Logic));
}

#[test]
fn testHasMetadataForReturnsFalse() {
    assert!(!BlackHoleMetadataFactory.has_metadata_for(&Value::string("foo")));
}
