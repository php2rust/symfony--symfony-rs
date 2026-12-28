//! Port of TypeTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/TypeTest.php

use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::type_constraint::Type;
use php2rs_rustfony_validator::exception::Class;

#[test]
fn testMissingType() {
    let Err(error) = Type::new(None, None, Common::default()) else {
        panic!("expected a MissingOptionsException");
    };
    assert!(matches!(error.class, Class::MissingOptions(_)));
    assert!(error.message.contains(&format!(
        "The options \"type\" must be set for constraint \"{}\".",
        Type::CLASS
    )));
}

#[test]
fn testAttributes() {
    use php2rs_rustfony_validator::constraints::Names;

    use crate::common::{
        attached_data, default_groups, load_attributes, my_group, property_constraint,
    };

    let metadata = load_attributes("TypeDummy");

    let a: Type = property_constraint(&metadata, "a");
    assert_eq!(a.r#type, Names::One("integer".to_owned()));

    let b: Type = property_constraint(&metadata, "b");
    assert_eq!(b.r#type, Names::One("DateTimeImmutable".to_owned()));
    assert_eq!(b.message, "myMessage");
    assert_eq!(b.base.groups(), default_groups("TypeDummy"));

    let c: Type = property_constraint(&metadata, "c");
    assert_eq!(
        c.r#type,
        Names::Many(vec!["string".to_owned(), "array".to_owned()])
    );
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}
