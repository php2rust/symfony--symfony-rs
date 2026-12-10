//! Port of LessThanOrEqualTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/LessThanOrEqualTest.php

use crate::common::comparison_attributes;

#[test]
fn testAttributes() {
    comparison_attributes("LessThanOrEqualDummy");
}
