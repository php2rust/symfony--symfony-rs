//! Port of DivisibleByTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/DivisibleByTest.php

use crate::common::comparison_attributes;

#[test]
fn testAttributes() {
    comparison_attributes("DivisibleByDummy");
}
