//! Port of Symfony\Component\Console\Messenger\RunCommandContext.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Messenger/RunCommandContext.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Value};

use super::RunCommandMessage;

/// `RunCommandContext`: a command's message, exit code and output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunCommandContext {
    /// `$message`.
    pub message: RunCommandMessage,
    /// `$exitCode`.
    pub exit_code: i64,
    /// `$output`.
    pub output: String,
}

impl RunCommandContext {
    /// `new RunCommandContext($message, $exitCode, $output)`.
    pub const fn new(message: RunCommandMessage, exit_code: i64, output: String) -> Self {
        Self {
            message,
            exit_code,
            output,
        }
    }
}

impl RunCommandContext {
    /// `RunCommandContext::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Console\\Messenger\\RunCommandContext";
}

/// The context as a PHP object (`extends RunCommandMessage`): its public
/// properties.
impl PhpObject for RunCommandContext {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = self.message.properties();
        properties.insert("exitCode", Value::Int(self.exit_code));
        properties.insert("output", Value::from(self.output.as_str()));
        properties
    }

    fn to_php_string(&self) -> Option<PhpString> {
        self.message.to_php_string()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case(RunCommandMessage::CLASS) || self.message.instance_of(class)
    }
}
