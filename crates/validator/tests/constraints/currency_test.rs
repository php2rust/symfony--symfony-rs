//! Port of CurrencyTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/CurrencyTest.php

use php2rs_rustfony_validator::constraints::currency::Currency;

use crate::common::message_constraint_attributes;

#[test]
fn testAttributes() {
    message_constraint_attributes("CurrencyDummy", |c| {
        c.downcast_ref::<Currency>()
            .map_or_else(String::new, |c| c.message.clone())
    });
}
