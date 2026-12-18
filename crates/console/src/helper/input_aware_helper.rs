//! Port of Symfony\Component\Console\Helper\InputAwareHelper.php.
//!
//! Upstream's abstract class holds `protected InputInterface $input`. A
//! Rust helper holds an [`InputAwareHelper`] as a field, returns it from
//! [`HelperInterface::as_input_aware`], and reads the input with
//! [`InputAwareHelper::input`]. PHP's helper shares the input object;
//! here the helper holds a copy, which `Command::run()` gives again
//! after it binds the input and after `interact()` (so `execute()` sees
//! the same values as in PHP). Values the command sets later in
//! `execute()` are not seen. `Command::run()` gives the copy also when
//! the command runs without an application.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Helper/InputAwareHelper.php
//!
//! [`HelperInterface::as_input_aware`]: super::helper_set::HelperInterface::as_input_aware

use std::sync::{Mutex, PoisonError};

use crate::input::input::Input;
use crate::input::input_aware_interface::InputAwareInterface;

/// `InputAwareHelper`'s `$input`.
#[derive(Debug, Default)]
pub struct InputAwareHelper {
    input: Mutex<Option<Input>>,
}

impl InputAwareHelper {
    /// No input yet (PHP's uninitialized typed property).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            input: Mutex::new(None),
        }
    }

    /// `$this->input`; `None` before `setInput()`.
    #[must_use]
    pub fn input(&self) -> Option<Input> {
        self.input
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl InputAwareInterface for InputAwareHelper {
    fn set_input(&self, input: &Input) {
        *self.input.lock().unwrap_or_else(PoisonError::into_inner) = Some(input.clone());
    }
}
