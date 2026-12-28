//! Port of the `Action\Input` namespace of
//! symfony/microsoft-teams-notifier: `InputInterface`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/microsoft-teams-notifier Action/Input/InputInterface.php

use php2rs_compatibility_tools::value::PhpArray;

pub mod abstract_input;
pub mod date_input;
pub mod multi_choice_input;
pub mod text_input;

pub use abstract_input::AbstractInput;
pub use date_input::DateInput;
pub use multi_choice_input::MultiChoiceInput;
pub use text_input::TextInput;

/// `interface InputInterface`.
pub trait InputInterface {
    /// `toArray()`.
    fn to_array(&self) -> PhpArray;
}
