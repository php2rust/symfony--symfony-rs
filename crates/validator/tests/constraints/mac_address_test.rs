//! Port of MacAddressTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/MacAddressTest.php

use php2rs_rustfony_validator::constraints::Normalizer;
use php2rs_rustfony_validator::constraints::mac_address::{MacAddress, MacAddressOptions};
use php2rs_rustfony_validator::exception::Error;

#[test]
fn testNormalizerCanBeSet() -> Result<(), Error> {
    let mac = MacAddress::new(MacAddressOptions {
        normalizer: Some(Normalizer::trim()),
        ..MacAddressOptions::default()
    })?;
    assert_eq!(
        mac.normalizer.as_ref().and_then(Normalizer::name),
        Some("trim")
    );
    Ok(())
}

#[test]
fn testAttributes() {
    use crate::common::{
        attached_data, default_groups, load_attributes, my_group, property_constraint,
    };

    let metadata = load_attributes("MacAddressDummy");

    let a: MacAddress = property_constraint(&metadata, "a");
    assert_eq!(a.message, "myMessage");
    assert_eq!(
        a.normalizer.as_ref().and_then(Normalizer::name),
        Some("trim")
    );
    assert_eq!(a.r#type, MacAddress::ALL);
    assert_eq!(a.base.groups(), default_groups("MacAddressDummy"));

    let b: MacAddress = property_constraint(&metadata, "b");
    assert_eq!(b.r#type, MacAddress::LOCAL_UNICAST);
    assert_eq!(b.base.groups(), default_groups("MacAddressDummy"));

    let c: MacAddress = property_constraint(&metadata, "c");
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}
