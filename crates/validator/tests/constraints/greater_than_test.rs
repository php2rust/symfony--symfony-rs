//! Port of GreaterThanTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/GreaterThanTest.php

use crate::common::comparison_attributes;

#[test]
fn testAttributes() {
    comparison_attributes("GreaterThanDummy");
}
