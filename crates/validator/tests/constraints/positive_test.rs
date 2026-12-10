//! Port of PositiveTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/PositiveTest.php

use crate::common::zero_comparison_attributes;

#[test]
fn testAttributes() {
    zero_comparison_attributes("PositiveDummy");
}
