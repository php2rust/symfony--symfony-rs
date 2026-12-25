//! Port of LessThanValidatorWithNegativeConstraintTest.php: the tests that upstream does not
//! skip and that are not the ones of `LessThanValidatorTest`.
//!
//! Upstream: symfony/validator Tests/Constraints/LessThanValidatorWithNegativeConstraintTest.php

use std::sync::Arc;

use symfony_validator::ConstraintRef;
use symfony_validator::constraints::abstract_comparison::ZeroComparisonOptions;
use symfony_validator::constraints::comparisons::{LessThan, LessThanValidator, Negative};
use symfony_validator::exception::Error;

use crate::constraints::abstract_comparison_validator_test_case as case;

#[test]
fn testNonNumericValue() -> Result<(), Error> {
    let constraint: ConstraintRef = Arc::new(Negative::new(ZeroComparisonOptions {
        message: Some("Constraint Message".to_owned()),
        ..ZeroComparisonOptions::default()
    }));
    case::non_numeric_value(
        || Arc::new(LessThanValidator::default()),
        &constraint,
        "-abc",
        LessThan::TOO_HIGH_ERROR,
    )
}
