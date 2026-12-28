//! Port of GreaterThanOrEqualValidatorWithPositiveOrZeroConstraintTest.php: the tests that upstream does not
//! skip and that are not the ones of `GreaterThanOrEqualValidatorTest`.
//!
//! Upstream: symfony/validator Tests/Constraints/GreaterThanOrEqualValidatorWithPositiveOrZeroConstraintTest.php

use std::sync::Arc;

use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::constraints::abstract_comparison::ZeroComparisonOptions;
use php2rs_rustfony_validator::constraints::comparisons::{
    GreaterThanOrEqual, GreaterThanOrEqualValidator, PositiveOrZero,
};
use php2rs_rustfony_validator::exception::Error;

use crate::constraints::abstract_comparison_validator_test_case as case;

#[test]
fn testNonNumericValue() -> Result<(), Error> {
    let constraint: ConstraintRef = Arc::new(PositiveOrZero::new(ZeroComparisonOptions {
        message: Some("Constraint Message".to_owned()),
        ..ZeroComparisonOptions::default()
    }));
    case::non_numeric_value(
        || Arc::new(GreaterThanOrEqualValidator::default()),
        &constraint,
        "abc",
        GreaterThanOrEqual::TOO_LOW_ERROR,
    )
}
