//! What the intl choice type tests share: the choice views of a field,
//! and `assertContainsEquals()` over them.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::choice_list::view::ChoiceView;
use php2rs_rustfony_form::exception::Error;

use super::base_type_test_case::{self as base, Case};
use crate::common::equals;

/// `$this->factory->create(static::TESTED_TYPE, $data, $options)
/// ->createView()->vars['choices']`.
pub fn choices_with(case: &Case, data: Value, options: PhpArray) -> Result<PhpArray, Error> {
    let view = base::factory()
        .create(case.tested_type, data, options)?
        .create_view(None)?;
    Ok(match view.var("choices") {
        Value::Array(choices) => choices,
        _ => PhpArray::new(),
    })
}

/// [`choices_with`] for `null` data.
pub fn choices(case: &Case, options: PhpArray) -> Result<PhpArray, Error> {
    choices_with(case, Value::Null, options)
}

/// `new ChoiceView($value, $value, $label)`.
pub fn choice(value: &str, label: &str) -> Value {
    ChoiceView::new(
        Value::from(value),
        value,
        Value::from(label),
        PhpArray::new(),
        PhpArray::new(),
    )
    .object()
}

/// Whether `choices` holds a value equal (`==`) to `needle`.
pub fn contains_equals(choices: &PhpArray, needle: &Value) -> bool {
    choices.iter().any(|(_, choice)| equals(needle, choice))
}

/// `assertContainsEquals(new ChoiceView($value, $value, $label),
/// $choices)`.
#[track_caller]
pub fn assert_contains_choice(choices: &PhpArray, value: &str, label: &str) {
    assert!(
        contains_equals(choices, &choice(value, label)),
        "no choice {value} \"{label}\""
    );
}

/// `assertNotContainsEquals(new ChoiceView($value, $value, $label),
/// $choices)`.
#[track_caller]
pub fn assert_not_contains_choice(choices: &PhpArray, value: &str, label: &str) {
    assert!(
        !contains_equals(choices, &choice(value, label)),
        "unexpected choice {value} \"{label}\""
    );
}

/// The `value` of each choice view.
pub fn values(choices: &PhpArray) -> Vec<String> {
    choices
        .iter()
        .filter_map(|(_, choice)| {
            choice
                .as_object()?
                .downcast_ref::<ChoiceView>()
                .map(|view| view.value.to_string_lossy().into_owned())
        })
        .collect()
}
