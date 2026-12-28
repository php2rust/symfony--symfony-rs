//! Port of LanguageTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/LanguageTest.php

use php2rs_rustfony_validator::constraints::language::Language;

use crate::common::{
    attached_data, default_groups, load_attributes, my_group, property_constraint,
};

#[test]
fn testAttributes() {
    let metadata = load_attributes("LanguageDummy");

    let a: Language = property_constraint(&metadata, "a");
    assert!(!a.alpha3);

    let b: Language = property_constraint(&metadata, "b");
    assert_eq!(b.message, "myMessage");
    assert!(b.alpha3);
    assert_eq!(b.base.groups(), default_groups("LanguageDummy"));

    let c: Language = property_constraint(&metadata, "c");
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}
