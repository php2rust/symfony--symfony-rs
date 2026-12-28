//! Port of ObjectTypeTest.php.
//!
//! Upstream: symfony/type-info Tests/Type/ObjectTypeTest.php

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_rustfony_type_info::TypeIdentifier;
use php2rs_rustfony_type_info::ty::ObjectType;

use crate::common::{TEST_CASE, fixtures, s, this};

const SELF: &str = "Symfony\\Component\\TypeInfo\\Tests\\Type\\ObjectTypeTest";

#[test]
fn testToString() {
    assert_eq!(ObjectType::new(SELF).to_string(), SELF);
}

#[test]
fn testIsIdentifiedBy() {
    fixtures();
    let t = ObjectType::new(SELF);
    assert!(!t.is_identified_by(&[TypeIdentifier::Array.into()]));
    assert!(t.is_identified_by(&[TypeIdentifier::Object.into()]));
    assert!(!t.is_identified_by(&["array".into()]));
    assert!(t.is_identified_by(&["object".into()]));
    assert!(t.is_identified_by(&[SELF.into()]));
    assert!(!t.is_identified_by(&["stdClass".into()]));
    assert!(t.is_identified_by(&["array".into(), "object".into()]));
}

#[test]
fn testAccepts() {
    assert!(!ObjectType::new(SELF).accepts(&s("string")));
    assert!(!ObjectType::new(SELF).accepts(&StdClass::object(PhpArray::new())));
    assert!(ObjectType::new(TEST_CASE).accepts(&this(SELF)));
    assert!(ObjectType::new(SELF).accepts(&this(SELF)));
}
