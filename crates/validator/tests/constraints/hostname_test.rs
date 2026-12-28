//! Port of HostnameTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/HostnameTest.php

use php2rs_rustfony_validator::constraints::hostname::Hostname;

use crate::common::{
    attached_data, default_groups, load_attributes, my_group, property_constraint,
};

#[test]
fn testAttributes() {
    let metadata = load_attributes("HostnameDummy");

    let a: Hostname = property_constraint(&metadata, "a");
    assert!(a.require_tld);

    let b: Hostname = property_constraint(&metadata, "b");
    assert!(!b.require_tld);
    assert_eq!(b.message, "myMessage");
    assert_eq!(b.base.groups(), default_groups("HostnameDummy"));

    let c: Hostname = property_constraint(&metadata, "c");
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}
