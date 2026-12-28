//! Port of Symfony\Component\Validator\Constraints\LessThan.php and the
//! other comparison constraints (`LessThanOrEqual`, `GreaterThan`,
//! `GreaterThanOrEqual`, `EqualTo`, `NotEqualTo`, `IdenticalTo`,
//! `NotIdenticalTo`, and `Positive`, `PositiveOrZero`, `Negative`,
//! `NegativeOrZero`, which compare with 0), with their validators.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/LessThan.php Constraints/LessThanValidator.php Constraints/LessThanOrEqual.php Constraints/LessThanOrEqualValidator.php Constraints/GreaterThan.php Constraints/GreaterThanValidator.php Constraints/GreaterThanOrEqual.php Constraints/GreaterThanOrEqualValidator.php Constraints/EqualTo.php Constraints/EqualToValidator.php Constraints/NotEqualTo.php Constraints/NotEqualToValidator.php Constraints/IdenticalTo.php Constraints/IdenticalToValidator.php Constraints/NotIdenticalTo.php Constraints/NotIdenticalToValidator.php Constraints/Positive.php Constraints/PositiveOrZero.php Constraints/Negative.php Constraints/NegativeOrZero.php

use std::cmp::Ordering;

use php2rs_compatibility_tools::value::{Value, ops};

use crate::constraints::abstract_comparison::{
    comparison_constraint, comparison_validator, zero_comparison_constraint,
};
use crate::constraints::bc_math_number::{self, equal};
use crate::constraints::comparable_values::can_be_compared;

comparison_constraint!(
    /// `LessThan`.
    LessThan,
    "Symfony\\Component\\Validator\\Constraints\\LessThan",
    "This value should be less than {{ compared_value }}.",
    errors[TOO_HIGH_ERROR = "079d7420-2d13-460c-8756-de810eeb37d2"]
);

comparison_constraint!(
    /// `LessThanOrEqual`.
    LessThanOrEqual,
    "Symfony\\Component\\Validator\\Constraints\\LessThanOrEqual",
    "This value should be less than or equal to {{ compared_value }}.",
    errors[TOO_HIGH_ERROR = "30fbb013-d015-4232-8b3b-8f3be97a7e14"]
);

comparison_constraint!(
    /// `GreaterThan`.
    GreaterThan,
    "Symfony\\Component\\Validator\\Constraints\\GreaterThan",
    "This value should be greater than {{ compared_value }}.",
    errors[TOO_LOW_ERROR = "778b7ae0-84d3-481a-9dec-35fdb64b1d78"]
);

comparison_constraint!(
    /// `GreaterThanOrEqual`.
    GreaterThanOrEqual,
    "Symfony\\Component\\Validator\\Constraints\\GreaterThanOrEqual",
    "This value should be greater than or equal to {{ compared_value }}.",
    errors[TOO_LOW_ERROR = "ea4e51d1-3342-48bd-87f1-9e672cd90cad"]
);

comparison_constraint!(
    /// `EqualTo`.
    EqualTo,
    "Symfony\\Component\\Validator\\Constraints\\EqualTo",
    "This value should be equal to {{ compared_value }}.",
    errors[NOT_EQUAL_ERROR = "478618a7-95ba-473d-9101-cabd45e49115"]
);

comparison_constraint!(
    /// `NotEqualTo`.
    NotEqualTo,
    "Symfony\\Component\\Validator\\Constraints\\NotEqualTo",
    "This value should not be equal to {{ compared_value }}.",
    errors[IS_EQUAL_ERROR = "aa2e33da-25c8-4d76-8c6c-812f02ea89dd"]
);

comparison_constraint!(
    /// `IdenticalTo`.
    IdenticalTo,
    "Symfony\\Component\\Validator\\Constraints\\IdenticalTo",
    "This value should be identical to {{ compared_value_type }} {{ compared_value }}.",
    errors[NOT_IDENTICAL_ERROR = "2a8cc50f-58a2-4536-875e-060a2ce69ed5"]
);

comparison_constraint!(
    /// `NotIdenticalTo`.
    NotIdenticalTo,
    "Symfony\\Component\\Validator\\Constraints\\NotIdenticalTo",
    "This value should not be identical to {{ compared_value_type }} {{ compared_value }}.",
    errors[IS_IDENTICAL_ERROR = "4aaac518-0dda-4129-a6d9-e216b9b454a0"]
);

zero_comparison_constraint!(
    /// `Positive`: greater than 0.
    Positive,
    "Symfony\\Component\\Validator\\Constraints\\Positive",
    "This value should be positive.",
    extends GreaterThan
);

zero_comparison_constraint!(
    /// `PositiveOrZero`: greater than or equal to 0.
    PositiveOrZero,
    "Symfony\\Component\\Validator\\Constraints\\PositiveOrZero",
    "This value should be either positive or zero.",
    extends GreaterThanOrEqual
);

zero_comparison_constraint!(
    /// `Negative`: less than 0.
    Negative,
    "Symfony\\Component\\Validator\\Constraints\\Negative",
    "This value should be negative.",
    extends LessThan
);

zero_comparison_constraint!(
    /// `NegativeOrZero`: less than or equal to 0.
    NegativeOrZero,
    "Symfony\\Component\\Validator\\Constraints\\NegativeOrZero",
    "This value should be either negative or zero.",
    extends LessThanOrEqual
);

/// `$value1 < $value2`.
fn less(value1: &Value, value2: &Value) -> bool {
    bc_math_number::less(value1, value2)
        .unwrap_or_else(|| ops::compare(value1, value2) == Ordering::Less)
}

/// `$value1 <= $value2` (an uncomparable pair is not).
fn less_or_equal(value1: &Value, value2: &Value) -> bool {
    bc_math_number::less_or_equal(value1, value2)
        .unwrap_or_else(|| ops::compare(value1, value2) != Ordering::Greater)
}

comparison_validator!(
    /// `LessThanValidator`.
    LessThanValidator,
    LessThan::TOO_HIGH_ERROR,
    |value1, value2| Ok(value2.is_null() || can_be_compared(value1, value2) && less(value1, value2))
);

comparison_validator!(
    /// `LessThanOrEqualValidator`.
    LessThanOrEqualValidator,
    LessThanOrEqual::TOO_HIGH_ERROR,
    |value1, value2| Ok(
        value2.is_null() || can_be_compared(value1, value2) && less_or_equal(value1, value2)
    )
);

// PHP reads `$a > $b` as `$b < $a`, and `$a >= $b` as `$b <= $a`.
comparison_validator!(
    /// `GreaterThanValidator`.
    GreaterThanValidator,
    GreaterThan::TOO_LOW_ERROR,
    |value1, value2| Ok(value2.is_null() || can_be_compared(value1, value2) && less(value2, value1))
);

comparison_validator!(
    /// `GreaterThanOrEqualValidator`.
    GreaterThanOrEqualValidator,
    GreaterThanOrEqual::TOO_LOW_ERROR,
    |value1, value2| Ok(
        value2.is_null() || can_be_compared(value1, value2) && less_or_equal(value2, value1)
    )
);

comparison_validator!(
    /// `EqualToValidator`.
    EqualToValidator,
    EqualTo::NOT_EQUAL_ERROR,
    |value1, value2| Ok(equal(value1, value2))
);

comparison_validator!(
    /// `NotEqualToValidator`.
    NotEqualToValidator,
    NotEqualTo::IS_EQUAL_ERROR,
    |value1, value2| Ok(!equal(value1, value2))
);

comparison_validator!(
    /// `IdenticalToValidator`.
    IdenticalToValidator,
    IdenticalTo::NOT_IDENTICAL_ERROR,
    |value1: &Value, value2| Ok(value1.identical(value2))
);

comparison_validator!(
    /// `NotIdenticalToValidator`.
    NotIdenticalToValidator,
    NotIdenticalTo::IS_IDENTICAL_ERROR,
    |value1: &Value, value2| Ok(!value1.identical(value2))
);
