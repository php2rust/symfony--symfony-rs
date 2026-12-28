//! Port of LuhnTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/LuhnTest.php

use php2rs_rustfony_validator::constraints::luhn::Luhn;

use crate::common::message_constraint_attributes;

#[test]
fn testAttributes() {
    message_constraint_attributes("LuhnDummy", |c| {
        c.downcast_ref::<Luhn>()
            .map_or_else(String::new, |c| c.message.clone())
    });
}
