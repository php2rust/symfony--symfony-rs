//! Port of IdenticalToTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/IdenticalToTest.php

use crate::common::comparison_attributes;

#[test]
fn testAttributes() {
    comparison_attributes("IdenticalToDummy");
}
