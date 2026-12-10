//! Port of GreaterThanOrEqualTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/GreaterThanOrEqualTest.php

use crate::common::comparison_attributes;

#[test]
fn testAttributes() {
    comparison_attributes("GreaterThanOrEqualDummy");
}
