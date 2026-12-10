//! Port of NotEqualToTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/NotEqualToTest.php

use crate::common::comparison_attributes;

#[test]
fn testAttributes() {
    comparison_attributes("NotEqualToDummy");
}
