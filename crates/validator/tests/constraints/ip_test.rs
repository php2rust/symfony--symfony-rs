//! Port of IpTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/IpTest.php

use php2rs_rustfony_validator::constraints::Normalizer;
use php2rs_rustfony_validator::constraints::ip::{Ip, IpOptions};
use php2rs_rustfony_validator::exception::Error;

#[test]
fn testNormalizerCanBeSet() -> Result<(), Error> {
    let ip = Ip::new(IpOptions {
        normalizer: Some(Normalizer::trim()),
        ..IpOptions::default()
    })?;
    assert_eq!(
        ip.normalizer.as_ref().and_then(Normalizer::name),
        Some("trim")
    );
    Ok(())
}

#[test]
fn testAttributes() {
    use crate::common::{
        attached_data, default_groups, load_attributes, my_group, property_constraint,
    };

    let metadata = load_attributes("IpDummy");

    let a: Ip = property_constraint(&metadata, "a");
    assert_eq!(a.version, Ip::V4);

    let b: Ip = property_constraint(&metadata, "b");
    assert_eq!(b.version, Ip::V6);
    assert_eq!(b.message, "myMessage");
    assert_eq!(
        b.normalizer.as_ref().and_then(Normalizer::name),
        Some("trim")
    );
    assert_eq!(b.base.groups(), default_groups("IpDummy"));

    let c: Ip = property_constraint(&metadata, "c");
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}
