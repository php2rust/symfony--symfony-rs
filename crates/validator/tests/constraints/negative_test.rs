//! Port of NegativeTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/NegativeTest.php

use crate::common::zero_comparison_attributes;

#[test]
fn testAttributes() {
    zero_comparison_attributes("NegativeDummy");
}
