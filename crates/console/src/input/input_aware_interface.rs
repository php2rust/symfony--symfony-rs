//! Port of Symfony\Component\Console\Input\InputAwareInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Input/InputAwareInterface.php

use super::input::Input;

/// `InputAwareInterface`: a class that depends on the console input.
/// `Application::doRunCommand()` gives the input to each helper of the
/// command's helper set that implements it.
///
/// It takes `&self`, as helpers are shared (`Arc`): an implementation
/// keeps the input behind a lock, as [`InputAwareHelper`] does.
///
/// [`InputAwareHelper`]: crate::helper::input_aware_helper::InputAwareHelper
pub trait InputAwareInterface {
    /// `setInput($input)`.
    fn set_input(&self, input: &Input);
}
