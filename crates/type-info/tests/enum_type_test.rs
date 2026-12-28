//! Port of EnumTypeTest.php.
//!
//! Upstream: symfony/type-info Tests/Type/EnumTypeTest.php

use php2rs_rustfony_type_info::ty::EnumType;

use crate::common::{DUMMY_ENUM, dummy_enum_one, s};

#[test]
fn testToString() {
    assert_eq!(EnumType::new(DUMMY_ENUM).to_string(), DUMMY_ENUM);
}

#[test]
fn testAccepts() {
    let t = EnumType::new(DUMMY_ENUM);
    assert!(!t.accepts(&s("string")));
    assert!(t.accepts(&dummy_enum_one()));
}
