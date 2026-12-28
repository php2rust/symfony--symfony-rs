//! Port of ChoiceListAssertionTrait.php.
//!
//! Upstream: symfony/form Tests/ChoiceList/ChoiceListAssertionTrait.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::choice_list::{ArrayChoiceList, ChoiceListInterface, LazyChoiceList};
use php2rs_rustfony_form::exception::Error;

use crate::common::assert_equals;

/// `assertEqualsArrayChoiceList()`.
pub fn assert_equals_array_choice_list(
    expected: &ArrayChoiceList,
    actual: &dyn ChoiceListInterface,
) -> Result<(), Error> {
    assert!(
        actual.as_any().is::<ArrayChoiceList>(),
        "not an ArrayChoiceList"
    );
    assert_equals(
        &Value::from(expected.get_choices()?),
        &Value::from(actual.get_choices()?),
    );
    assert_equals(
        &Value::from(expected.get_structured_values()?),
        &Value::from(actual.get_structured_values()?),
    );
    assert_equals(
        &Value::from(expected.get_original_keys()?),
        &Value::from(actual.get_original_keys()?),
    );
    Ok(())
}

/// `assertEqualsLazyChoiceList()`.
pub fn assert_equals_lazy_choice_list(
    expected: &LazyChoiceList,
    actual: &dyn ChoiceListInterface,
) -> Result<(), Error> {
    assert!(
        actual.as_any().is::<LazyChoiceList>(),
        "not a LazyChoiceList"
    );
    assert_equals(
        &Value::from(expected.get_choices()?),
        &Value::from(actual.get_choices()?),
    );
    assert_equals(
        &Value::from(expected.get_values()?),
        &Value::from(actual.get_values()?),
    );
    assert_equals(
        &Value::from(expected.get_original_keys()?),
        &Value::from(actual.get_original_keys()?),
    );
    Ok(())
}
