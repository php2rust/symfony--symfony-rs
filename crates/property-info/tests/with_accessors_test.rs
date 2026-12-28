//! Port of WithAccessorsTest.php.
//!
//! Upstream: symfony/property-info Tests/Attribute/WithAccessorsTest.php

use php2rs_rustfony_property_info::attribute::WithAccessors;
use php2rs_rustfony_property_info::exception::LOGIC_EXCEPTION;
use rstest::rstest;

/// The class and the message of what the constructor throws.
fn thrown(adder: Option<&str>, remover: Option<&str>) -> Option<(String, String)> {
    WithAccessors::new(
        None,
        None,
        adder.map(str::to_owned),
        remover.map(str::to_owned),
    )
    .err()
    .map(|e| {
        let message = String::from_utf8_lossy(&e.message).into_owned();
        (e.class, message)
    })
}

#[test]
fn testExceptionIsThrownWhenNoAccessorsAreDefined() {
    assert_eq!(
        Some((
            LOGIC_EXCEPTION.to_owned(),
            "At least one of \"getter\", \"setter\", \"adder\", or \"remover\" must be defined."
                .to_owned()
        )),
        thrown(None, None)
    );
}

#[rstest]
#[case(Some("foo"), None)]
#[case(None, Some("foo"))]
fn testExceptionIsThrownWhenOnlyAdderOrRemoverAreDefined(
    #[case] adder: Option<&str>,
    #[case] remover: Option<&str>,
) {
    assert_eq!(
        Some((
            LOGIC_EXCEPTION.to_owned(),
            "Both \"adder\" and \"remover\" must be defined when either is set.".to_owned()
        )),
        thrown(adder, remover)
    );
}
