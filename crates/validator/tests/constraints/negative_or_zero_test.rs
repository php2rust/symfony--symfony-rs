//! Port of NegativeOrZeroTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/NegativeOrZeroTest.php

use crate::common::zero_comparison_attributes;

#[test]
fn testAttributes() {
    zero_comparison_attributes("NegativeOrZeroDummy");
}
