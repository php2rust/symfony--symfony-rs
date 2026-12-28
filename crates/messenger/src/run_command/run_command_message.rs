//! Port of Symfony\Component\Console\Messenger\RunCommandMessage.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Messenger/RunCommandMessage.php

use std::fmt;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Value, php_array};

/// `RunCommandMessage`: the command line to run.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's two public bool properties"
)]
pub struct RunCommandMessage {
    /// `$input`.
    pub input: String,
    /// `$throwOnFailure`: if the command has a non-zero exit code, throw
    /// [`RunCommandFailedException`](super::RunCommandFailedException).
    pub throw_on_failure: bool,
    /// `$catchExceptions`: see `Application::setCatchExceptions()`.
    pub catch_exceptions: bool,
}

impl RunCommandMessage {
    /// `new RunCommandMessage($input, $throwOnFailure, $catchExceptions)`.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "mirrors the upstream constructor's bool parameters"
    )]
    pub fn new(input: &str, throw_on_failure: bool, catch_exceptions: bool) -> Self {
        Self {
            input: input.to_owned(),
            throw_on_failure,
            catch_exceptions,
        }
    }

    /// `RunCommandMessage::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Console\\Messenger\\RunCommandMessage";

    /// `new RunCommandMessage($input)`: throw on failure, do not catch
    /// exceptions.
    pub fn command(input: &str) -> Self {
        Self::new(input, true, false)
    }
}

/// `__toString()`: the input.
impl fmt::Display for RunCommandMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.input)
    }
}

/// The message as a PHP object: its public properties.
impl PhpObject for RunCommandMessage {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        php_array![
            "input" => self.input.as_str(),
            "throwOnFailure" => self.throw_on_failure,
            "catchExceptions" => self.catch_exceptions,
        ]
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.input.as_str()))
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case("Stringable")
    }
}

impl From<RunCommandMessage> for Value {
    fn from(message: RunCommandMessage) -> Self {
        Self::new_object(message)
    }
}
