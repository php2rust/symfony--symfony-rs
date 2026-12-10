//! Port of LessThanTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/LessThanTest.php

use crate::common::comparison_attributes;

#[test]
fn testAttributes() {
    comparison_attributes("LessThanDummy");
}
