//! Port of EqualToTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/EqualToTest.php

use crate::common::comparison_attributes;

#[test]
fn testAttributes() {
    comparison_attributes("EqualToDummy");
}
