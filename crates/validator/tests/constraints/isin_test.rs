//! Port of IsinTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/IsinTest.php

use symfony_validator::constraints::isin::Isin;

use crate::common::message_constraint_attributes;

#[test]
fn testAttributes() {
    message_constraint_attributes("IsinDummy", |c| {
        c.downcast_ref::<Isin>()
            .map_or_else(String::new, |c| c.message.clone())
    });
}
