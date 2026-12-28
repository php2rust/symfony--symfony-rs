//! Port of Symfony\Component\Notifier\Bridge\MicrosoftTeams\Test\Action\Input\AbstractInputTestCase.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/microsoft-teams-notifier Test/Action/Input/AbstractInputTestCase.php

use php2rs_compatibility_tools::value::{Key, Value};

use crate::action::input::AbstractInput;

/// `abstract class AbstractInputTestCase extends TestCase`: a test class
/// gives `createInput()`, and its tests call the functions of this module
/// with it.
pub trait AbstractInputTestCase {
    /// The input type.
    type Input: AbstractInput;

    /// `createInput()`.
    fn create_input(&self) -> Self::Input;
}

/// `$input->toArray()[$key]`.
fn entry<I: AbstractInput>(input: &I, key: &str) -> Value {
    input
        .to_array()
        .get(&Key::from(key))
        .cloned()
        .unwrap_or(Value::Null)
}

/// `testId()`.
///
/// # Panics
///
/// When the test fails.
pub fn test_id(test: &impl AbstractInputTestCase) {
    let value = "1234";
    let input = test.create_input().id(value);

    assert!(Value::from(value).identical(&entry(&input, "id")));
}

/// `testIsRequiredWithFalse()`.
///
/// # Panics
///
/// When the test fails.
pub fn test_is_required_with_false(test: &impl AbstractInputTestCase) {
    let input = test.create_input().is_required(false);

    assert!(Value::Bool(false).identical(&entry(&input, "isRequired")));
}

/// `testIsRequiredWithTrue()`.
///
/// # Panics
///
/// When the test fails.
pub fn test_is_required_with_true(test: &impl AbstractInputTestCase) {
    let input = test.create_input().is_required(true);

    assert!(Value::Bool(true).identical(&entry(&input, "isRequired")));
}

/// `testTitle()`.
///
/// # Panics
///
/// When the test fails.
pub fn test_title(test: &impl AbstractInputTestCase) {
    let value = "Hey Symfony!";
    let input = test.create_input().title(value);

    assert!(Value::from(value).identical(&entry(&input, "title")));
}

/// `testValue()`.
///
/// # Panics
///
/// When the test fails.
pub fn test_value(test: &impl AbstractInputTestCase) {
    let value = "Community power!";
    let input = test.create_input().value(value);

    assert!(Value::from(value).identical(&entry(&input, "value")));
}
