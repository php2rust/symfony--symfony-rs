//! Port of PositiveOrZeroTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/PositiveOrZeroTest.php

use crate::common::zero_comparison_attributes;

#[test]
fn testAttributes() {
    zero_comparison_attributes("PositiveOrZeroDummy");
}
