//! Port of Extension/Core/DataTransformer/DateIntervalTestCase.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataTransformer/DateIntervalTestCase.php

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_rustfony_form::php;

/// `new \DateInterval($duration)`.
pub fn interval(duration: &str) -> DateInterval {
    php::new_date_interval(duration.as_bytes()).unwrap_or_else(|e| panic!("{}", e.message))
}

/// `new \DateInterval($duration)` as a value.
pub fn interval_value(duration: &str) -> Value {
    Value::new_object(interval(duration))
}

/// `assertDateIntervalEquals($expected, $actual)`.
pub fn assert_date_interval_equals(expected: &DateInterval, actual: &Value) {
    let actual =
        php::date_interval_of(actual).unwrap_or_else(|| panic!("not a DateInterval: {actual:?}"));
    assert_eq!(
        expected.format("%RP%yY%mM%dDT%hH%iM%sS"),
        actual.format("%RP%yY%mM%dDT%hH%iM%sS")
    );
}
