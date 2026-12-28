//! Port of JsonTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/JsonTest.php

use php2rs_rustfony_validator::constraints::json::Json;

use crate::common::message_constraint_attributes;

#[test]
fn testAttributes() {
    message_constraint_attributes("JsonDummy", |c| {
        c.downcast_ref::<Json>()
            .map_or_else(String::new, |c| c.message.clone())
    });
}
