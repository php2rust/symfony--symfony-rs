//! Port of YamlTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/YamlTest.php

use php2rs_rustfony_validator::constraints::yaml::Yaml;
use symfony_yaml::Flags;

use crate::common::{
    attached_data, default_groups, load_attributes, my_group, property_constraint,
};

#[test]
fn testAttributes() {
    let metadata = load_attributes("YamlDummy");

    let b: Yaml = property_constraint(&metadata, "b");
    assert_eq!(b.message, "myMessage");
    assert_eq!(b.base.groups(), default_groups("YamlDummy"));

    let c: Yaml = property_constraint(&metadata, "c");
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());

    let d: Yaml = property_constraint(&metadata, "d");
    assert_eq!(
        d.flags,
        i64::from((Flags::PARSE_CONSTANT | Flags::PARSE_CUSTOM_TAGS).0)
    );
}
