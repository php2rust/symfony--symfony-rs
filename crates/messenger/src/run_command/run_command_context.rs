//! Port of Symfony\Component\Console\Messenger\RunCommandContext.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Messenger/RunCommandContext.php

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
