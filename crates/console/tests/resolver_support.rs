//! What the value resolver tests share: an `ArrayInput` over a
//! definition, and the reflected functions of their commands.
//!
//! Upstream: none

#![expect(
    clippy::expect_used,
    reason = "a helper's failed step is a test failure"
)]

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_console::attribute::reflection::reflection_member::FunctionSource;
use php2rs_rustfony_console::input::input::Input;
use php2rs_rustfony_console::input::input_definition::{InputDefinition, Item};

/// `new ArrayInput($parameters, new InputDefinition($items))`.
pub fn input(parameters: PhpArray, items: Vec<Item>) -> Input {
    Input::array(
        parameters,
        Some(InputDefinition::new(items).expect("InputDefinition")),
    )
    .expect("ArrayInput")
}

/// `new ArrayInput($parameters)`.
pub fn bare_input(parameters: PhpArray) -> Input {
    Input::array(parameters, None).expect("ArrayInput")
}

/// The `__invoke()` of an anonymous class.
pub fn invoke() -> FunctionSource {
    FunctionSource {
        name: "__invoke".to_owned(),
        class: Some("class@anonymous".to_owned()),
        ..FunctionSource::default()
    }
}

/// A closure (`static fn (...) => null`).
pub fn closure() -> FunctionSource {
    FunctionSource {
        name: "{closure}".to_owned(),
        ..FunctionSource::default()
    }
}
