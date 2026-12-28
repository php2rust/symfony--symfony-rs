//! Port of Extension/Validator/Type/BoundsTypeValidatorExtensionTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Validator/Type/BoundsTypeValidatorExtensionTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::extension::core::types::{bounds_type, form_type, integer_type};
use symfony_validator::constraints::Common;
use symfony_validator::constraints::callback::{Callback, CallbackTarget};
use symfony_validator::validator::ConstraintObject;

use super::base_validator_extension_test_case::{self as base, Result};
use crate::common::{assert_same, error_messages};

/// `createForm()`: `$this->factory->create(BoundsType::class, null, $options)`.
const TESTED_TYPE: &str = bounds_type::CLASS;

const EMPTY: &str = "The range is empty.";

/// `new Callback($callback)`: adds a violation when `is_empty` tells so.
fn violation_when(is_empty: impl Fn(&Value) -> bool + Send + Sync + 'static) -> PhpArray {
    let target = CallbackTarget::closure(move |range, context, _| {
        if is_empty(range) {
            context.add_violation(EMPTY, PhpArray::new())?;
        }
        Ok(())
    });
    PhpArray::list([ConstraintObject::value(std::sync::Arc::new(Callback::new(
        target,
        Common::default(),
    )))])
}

/// `isset($range['from'], $range['to']) && $range['from'] >= $range['to']`.
fn is_out_of_order(range: &Value) -> bool {
    let Value::Array(range) = range else {
        return false;
    };
    match (range.get(&Key::from("from")), range.get(&Key::from("to"))) {
        (Some(Value::Int(from)), Some(Value::Int(to))) => from >= to,
        _ => false,
    }
}

/// `assertSame($expected, $form->getConfig()->getOption('error_mapping'))`.
#[track_caller]
fn assert_error_mapping(expected: &PhpArray, options: PhpArray) -> Result {
    let form = base::create_form(TESTED_TYPE, options)?;
    match form.get_config().get_option("error_mapping", Value::Null) {
        Value::Array(mapping) => assert_same(expected, &mapping),
        other => panic!("{other:?} is not an array"),
    }
    Ok(())
}

#[test]
fn testErrorMapping() -> Result {
    assert_error_mapping(&arr!["." => "from"], PhpArray::new())
}

#[test]
fn testErrorMappingCanBeOverridden() -> Result {
    let mapping = arr!["." => "to"];
    assert_error_mapping(&mapping, arr!["error_mapping" => mapping.clone()])
}

#[test]
fn testAViolationOnTheRangeIsReportedOnTheLowerBound() -> Result {
    let form = base::create_form(
        TESTED_TYPE,
        arr!["type" => integer_type::CLASS, "constraints" => violation_when(is_out_of_order)],
    )?;

    form.submit(Value::from(arr!["from" => "60", "to" => "30"]), true)?;

    assert_eq!(Vec::<String>::new(), error_messages(&form)?);
    assert_eq!(Vec::<String>::new(), error_messages(&form.get("to")?)?);
    let from = form.get("from")?;
    assert_eq!(vec![EMPTY], error_messages(&from)?);
    let errors = from.get_errors(false, true)?;
    let origin = errors
        .offset_get(0)?
        .error()
        .and_then(|error| error.get_origin());
    assert_eq!(Some("from".to_owned()), origin.map(|form| form.get_name()));
    Ok(())
}

#[test]
fn testAViolationOnTheRangeStaysOnTheLowerBoundWithACompoundInnerType() -> Result {
    // a compound inner type bubbles its errors by default, which would move the violation
    // back to the range, away from the lower bound
    let form = base::create_form(
        TESTED_TYPE,
        arr!["type" => form_type::CLASS, "constraints" => violation_when(|_| true)],
    )?;

    form.submit(
        Value::from(arr!["from" => PhpArray::new(), "to" => PhpArray::new()]),
        true,
    )?;

    assert_eq!(Vec::<String>::new(), error_messages(&form)?);
    assert_eq!(vec![EMPTY], error_messages(&form.get("from")?)?);
    Ok(())
}

#[test]
fn testAValidRangeIsLeftAlone() -> Result {
    let form = base::create_form(
        TESTED_TYPE,
        arr!["type" => integer_type::CLASS, "constraints" => violation_when(is_out_of_order)],
    )?;

    form.submit(Value::from(arr!["from" => "18", "to" => "42"]), true)?;

    assert_eq!(0, form.get_errors(true, true)?.count());
    Ok(())
}

#[test]
fn testValidationGroupNullByDefault() -> Result {
    base::test_validation_group_null_by_default(TESTED_TYPE)
}

#[test]
fn testValidationGroupsTransformedToArray() -> Result {
    base::test_validation_groups_transformed_to_array(TESTED_TYPE)
}

#[test]
fn testValidationGroupsCanBeSetToArray() -> Result {
    base::test_validation_groups_can_be_set_to_array(TESTED_TYPE)
}

#[test]
fn testValidationGroupsCanBeSetToFalse() -> Result {
    base::test_validation_groups_can_be_set_to_false(TESTED_TYPE)
}

#[test]
fn testValidationGroupsCanBeSetToCallback() -> Result {
    base::test_validation_groups_can_be_set_to_callback(TESTED_TYPE)
}

#[test]
fn testValidationGroupsCanBeSetToClosure() -> Result {
    base::test_validation_groups_can_be_set_to_closure(TESTED_TYPE)
}

#[test]
fn testValidationGroupsCanBeSetToGroupSequence() -> Result {
    base::test_validation_groups_can_be_set_to_group_sequence(TESTED_TYPE)
}
