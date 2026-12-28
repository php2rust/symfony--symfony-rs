//! Port of BackedEnumTypeTest.php.
//!
//! Upstream: symfony/type-info Tests/Type/BackedEnumTypeTest.php

use php2rs_rustfony_type_info::TypeIdentifier;
use php2rs_rustfony_type_info::ty::{BackedEnumType, BuiltinType};

use crate::common::{DUMMY_BACKED_ENUM, TestResult, dummy_backed_enum_one, s};

#[test]
fn testCannotCreateInvalidBackingBuiltinType() {
    let e =
        BackedEnumType::new(DUMMY_BACKED_ENUM, BuiltinType::new(TypeIdentifier::Bool)).unwrap_err();
    assert_eq!(
        e.class(),
        "Symfony\\Component\\TypeInfo\\Exception\\InvalidArgumentException"
    );
}

#[test]
fn testToString() -> TestResult {
    let t = BackedEnumType::new(DUMMY_BACKED_ENUM, BuiltinType::new(TypeIdentifier::Int))?;
    assert_eq!(t.to_string(), DUMMY_BACKED_ENUM);
    Ok(())
}

#[test]
fn testAccepts() -> TestResult {
    let t = BackedEnumType::new(DUMMY_BACKED_ENUM, BuiltinType::new(TypeIdentifier::Int))?;
    assert!(!t.accepts(&s("string")));
    assert!(t.accepts(&dummy_backed_enum_one()));
    Ok(())
}
