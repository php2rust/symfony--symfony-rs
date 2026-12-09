//! Port of CardSchemeTest.php. testAttributes waits for the
//! `AttributeLoader`.
//!
//! Upstream: symfony/validator Tests/Constraints/CardSchemeTest.php

use symfony_validator::constraints::Common;
use symfony_validator::constraints::card_scheme::CardScheme;
use symfony_validator::exception::Class;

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
