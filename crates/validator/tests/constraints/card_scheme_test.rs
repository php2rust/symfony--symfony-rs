//! Port of CardSchemeTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/CardSchemeTest.php

use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::card_scheme::CardScheme;
use php2rs_rustfony_validator::exception::Class;

#[test]
fn testMissingSchemes() {
    let Err(error) = CardScheme::new(None, None, Common::default()) else {
        panic!("expected a MissingOptionsException");
    };
    assert!(matches!(error.class, Class::MissingOptions(_)));
    assert_eq!(
        error.message,
        format!(
            "The options \"schemes\" must be set for constraint \"{}\".",
            CardScheme::CLASS
        )
    );
}

#[test]
fn testAttributes() {
    use crate::common::{
        attached_data, default_groups, load_attributes, my_group, property_constraint,
    };

    let metadata = load_attributes("CardSchemeDummy");

    let a: CardScheme = property_constraint(&metadata, "a");
    assert_eq!(
        a.schemes.as_slice(),
        [CardScheme::MASTERCARD, CardScheme::VISA]
    );

    let b: CardScheme = property_constraint(&metadata, "b");
    assert_eq!(b.schemes.as_slice(), [CardScheme::AMEX]);
    assert_eq!(b.message, "myMessage");
    assert_eq!(b.base.groups(), default_groups("CardSchemeDummy"));

    let c: CardScheme = property_constraint(&metadata, "c");
    assert_eq!(c.schemes.as_slice(), [CardScheme::DINERS]);
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}
