//! Port of Symfony\Component\Process\Messenger: `RunProcessMessage`,
//! `RunProcessContext` and `RunProcessMessageHandler`. The handler is a
//! plain type here; the messenger crate routes messages to handlers.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/process Messenger/RunProcessMessage.php Messenger/RunProcessContext.php Messenger/RunProcessMessageHandler.php

use std::fmt;

use php2rs_compatibility_tools::value::PhpArray;

use crate::exception::{Error, Result};
use crate::process::Process;
use crate::process_utils::Input;

/// `Symfony\Component\Process\Exception\ProcessFailedException`.
const PROCESS_FAILED_EXCEPTION: &str =
    "Symfony\\Component\\Process\\Exception\\ProcessFailedException";

/// `RunProcessMessage`: a process to run, as a message.
#[derive(Debug, Clone)]
pub struct RunProcessMessage {
    pub command: Vec<String>,
    pub cwd: Option<String>,
    pub env: Option<PhpArray>,
    pub input: Option<Input>,
    pub timeout: Option<f64>,
    /// Set by `fromShellCommandline()`.
    pub command_line: Option<String>,
}

impl RunProcessMessage {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\Component\\Process\\Messenger\\RunProcessMessage";

    /// `new RunProcessMessage($command)` with the defaults (timeout 60).
    pub fn new<I, S>(command: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            command: command.into_iter().map(Into::into).collect(),
            cwd: None,
            env: None,
            input: None,
            timeout: Some(60.0),
            command_line: None,
        }
    }

    /// `new RunProcessMessage($command, $cwd)`.
    #[must_use]
    pub fn with_cwd(mut self, cwd: Option<&str>) -> Self {
        self.cwd = cwd.map(ToOwned::to_owned);
        self
    }

    /// `RunProcessMessage::fromShellCommandline($command, $cwd)` with the
    /// other defaults.
    pub fn from_shell_commandline(command: impl Into<String>, cwd: Option<&str>) -> Self {
        let mut message = Self::new(Vec::<String>::new()).with_cwd(cwd);
        message.command_line = Some(command.into());
        message
    }
}

impl fmt::Display for RunProcessMessage {
    /// `__toString()`: the command line, or the command's parts joined by
    /// spaces.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.command_line {
            Some(command_line) => f.write_str(command_line),
            None => f.write_str(&self.command.join(" ")),
        }
    }
}

/// `RunProcessContext`: the message and what its process gave.
#[derive(Debug, Clone)]
pub struct RunProcessContext {
    pub message: RunProcessMessage,
    pub exit_code: Option<i64>,
    pub output: Option<String>,
    pub error_output: Option<String>,
}

impl RunProcessContext {
    /// `new RunProcessContext($message, $process)`.
    pub fn new(message: RunProcessMessage, process: &Process) -> Result<Self> {
        let no_output = !process.is_started() || process.is_output_disabled();
        Ok(Self {
            message,
            exit_code: process.get_exit_code(),
            output: if no_output {
                None
            } else {
                Some(process.get_output()?)
            },
            error_output: if no_output {
                None
            } else {
                Some(process.get_error_output()?)
            },
        })
    }
}

/// `RunProcessMessageHandler`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RunProcessMessageHandler;

impl RunProcessMessageHandler {
    /// `__invoke($message)`: runs the process (`mustRun()`). A
    /// `ProcessFailedException` becomes a `RunProcessFailedException`
    /// with the context.
    #[expect(clippy::unused_self, reason = "PHP's __invoke() on a handler object")]
    pub fn invoke(self, message: &RunProcessMessage) -> Result<RunProcessContext> {
        let process = match &message.command_line {
            None => Process::with(
                message.command.clone(),
                message.cwd.as_deref(),
                message.env.clone(),
                message.input.clone(),
                message.timeout,
            )?,
            Some(command_line) => Process::from_shell_commandline_with(
                command_line.clone(),
                message.cwd.as_deref(),
                message.env.clone(),
                message.input.clone(),
                message.timeout,
            )?,
        };
        match process.must_run() {
            Ok(process) => RunProcessContext::new(message.clone(), process),
            Err(error) if error.instance_of(PROCESS_FAILED_EXCEPTION) => {
                let failed = error.get_process().unwrap_or(&process);
                let context = RunProcessContext::new(message.clone(), failed)?;
                Err(Error::run_process_failed(&error, context))
            }
            Err(error) => Err(error),
        }
    }
}
