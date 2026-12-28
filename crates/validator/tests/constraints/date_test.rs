//! Port of DateTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/DateTest.php

use php2rs_rustfony_validator::constraints::date::Date;

use crate::common::message_constraint_attributes;

#[test]
fn testAttributes() {
    message_constraint_attributes("DateDummy", |c| {
        c.downcast_ref::<Date>()
            .map_or_else(String::new, |c| c.message.clone())
    });
}
