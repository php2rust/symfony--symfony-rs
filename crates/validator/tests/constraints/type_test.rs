//! Port of TypeTest.php. testAttributes waits for the `AttributeLoader`.
//!
//! Upstream: symfony/validator Tests/Constraints/TypeTest.php

use symfony_validator::constraints::Common;
use symfony_validator::constraints::type_constraint::Type;
use symfony_validator::exception::Class;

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
