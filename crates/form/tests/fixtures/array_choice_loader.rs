//! Port of Tests/Fixtures/ArrayChoiceLoader.php: a `CallbackChoiceLoader`
//! whose callback returns the given choices.
//!
//! Upstream: symfony/form Tests/Fixtures/ArrayChoiceLoader.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_form::choice_list::loader::CallbackChoiceLoader;
use symfony_form::choice_list::loader::callback_choice_loader::returning;

/// `new ArrayChoiceLoader($choices)`.
pub fn array_choice_loader(choices: PhpArray) -> Arc<CallbackChoiceLoader> {
    Arc::new(CallbackChoiceLoader::new(returning(Value::from(choices))))
}
