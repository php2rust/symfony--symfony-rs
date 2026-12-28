//! Port of ValidTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/ValidTest.php

use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::valid::Valid;

use crate::common::{attached_data, load_attributes, my_group, property_constraint};

#[test]
fn testGroupsCanBeSet() {
    let constraint = Valid::new(
        Common {
            groups: Some(vec!["foo".to_owned()]),
            ..Common::default()
        },
        None,
    );
    assert_eq!(constraint.base.groups(), ["foo"]);
}

#[test]
fn testGroupsAreNullByDefault() {
    let constraint = Valid::new(Common::default(), None);
    assert_eq!(constraint.base.explicit_groups(), None);
}

#[test]
fn testAttributes() {
    let metadata = load_attributes("ValidDummy");

    let b: Valid = property_constraint(&metadata, "b");
    assert!(!b.traverse);
    assert_eq!(b.base.groups(), ["traverse_group"]);

    let c: Valid = property_constraint(&metadata, "c");
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}
