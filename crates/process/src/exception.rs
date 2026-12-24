//! Port of Symfony\Component\Process\Exception: `ExceptionInterface` and
//! its `InvalidArgumentException`, `LogicException`, `RuntimeException`,
//! `ProcessFailedException`, `ProcessSignaledException`,
//! `ProcessStartFailedException`, `ProcessTimedOutException` and
//! `RunProcessFailedException`, as one
//! error type with the class it stands for. What a callback throws passes
//! through with its own class and message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/process Exception/ExceptionInterface.php Exception/InvalidArgumentException.php Exception/LogicException.php Exception/RuntimeException.php Exception/ProcessFailedException.php Exception/ProcessSignaledException.php Exception/ProcessStartFailedException.php Exception/ProcessTimedOutException.php Exception/RunProcessFailedException.php

use std::fmt;
use std::fmt::Write as _;
use std::sync::Arc;

use php2rs_compatibility_tools::value as php_value;

use crate::messenger::RunProcessContext;
use crate::process::Process;

/// The class of an [`Error`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Class {
    /// `Symfony\Component\Process\Exception\InvalidArgumentException`.
    InvalidArgument,
    /// `Symfony\Component\Process\Exception\LogicException`.
    Logic,
    /// `Symfony\Component\Process\Exception\RuntimeException`.
    Runtime,
    /// `Symfony\Component\Process\Exception\ProcessFailedException`.
    ProcessFailed,
    /// `Symfony\Component\Process\Exception\ProcessSignaledException`.
    ProcessSignaled,
    /// `Symfony\Component\Process\Exception\ProcessStartFailedException`.
    ProcessStartFailed,
    /// `Symfony\Component\Process\Exception\ProcessTimedOutException`.
    ProcessTimedOut,
    /// `Symfony\Component\Process\Exception\RunProcessFailedException`.
    RunProcessFailed,
    /// An exception of another class: what a callback threw, or PHP's
    /// `\LogicException`.
    Other(String),
}

impl Class {
    /// The PHP class name.
    pub fn name(&self) -> &str {
        match self {
            Self::InvalidArgument => {
                "Symfony\\Component\\Process\\Exception\\InvalidArgumentException"
            }
            Self::Logic => "Symfony\\Component\\Process\\Exception\\LogicException",
            Self::Runtime => "Symfony\\Component\\Process\\Exception\\RuntimeException",
            Self::ProcessFailed => "Symfony\\Component\\Process\\Exception\\ProcessFailedException",
            Self::ProcessSignaled => {
                "Symfony\\Component\\Process\\Exception\\ProcessSignaledException"
            }
            Self::ProcessStartFailed => {
                "Symfony\\Component\\Process\\Exception\\ProcessStartFailedException"
            }
            Self::ProcessTimedOut => {
                "Symfony\\Component\\Process\\Exception\\ProcessTimedOutException"
            }
            Self::RunProcessFailed => {
                "Symfony\\Component\\Process\\Exception\\RunProcessFailedException"
            }
            Self::Other(name) => name,
        }
    }

    /// The PHP classes this class extends, nearest first (interfaces
    /// last).
    fn ancestors(&self) -> &'static [&'static str] {
        const RUNTIME: &str = "Symfony\\Component\\Process\\Exception\\RuntimeException";
        const FAILED: &str = "Symfony\\Component\\Process\\Exception\\ProcessFailedException";
        match self {
            Self::InvalidArgument => &["InvalidArgumentException", "LogicException"],
            Self::Logic => &["LogicException"],
            Self::Runtime => &["RuntimeException"],
            Self::ProcessFailed
            | Self::ProcessSignaled
            | Self::ProcessTimedOut
            | Self::RunProcessFailed => &[RUNTIME, "RuntimeException"],
            Self::ProcessStartFailed => &[FAILED, RUNTIME, "RuntimeException"],
            Self::Other(_) => &[],
        }
    }
}

/// `Symfony\Component\Process\Exception\ExceptionInterface`.
pub const EXCEPTION_INTERFACE: &str = "Symfony\\Component\\Process\\Exception\\ExceptionInterface";

/// `ProcessTimedOutException::TYPE_GENERAL`.
pub const TYPE_GENERAL: i64 = 1;
/// `ProcessTimedOutException::TYPE_IDLE`.
pub const TYPE_IDLE: i64 = 2;

/// A process exception, or what a callback threw.
#[derive(Debug, Clone)]
pub struct Error {
    class: Class,
    message: String,
    code: i64,
    /// `getProcess()` of the exceptions about a process.
    process: Option<Process>,
    /// `ProcessTimedOutException`'s `$timeoutType`.
    timeout_type: i64,
    /// `RunProcessFailedException`'s `$context`.
    context: Option<Arc<RunProcessContext>>,
}

impl Error {
    pub fn new(class: Class, message: impl Into<String>) -> Self {
        Self {
            class,
            message: message.into(),
            code: 0,
            process: None,
            timeout_type: 0,
            context: None,
        }
    }

    /// An `InvalidArgumentException`.
    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new(Class::InvalidArgument, message)
    }

    /// A `LogicException`.
    pub fn logic(message: impl Into<String>) -> Self {
        Self::new(Class::Logic, message)
    }

    /// A `RuntimeException`.
    pub fn runtime(message: impl Into<String>) -> Self {
        Self::new(Class::Runtime, message)
    }

    /// An exception of another class (what a callback threw).
    pub fn other(class: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(Class::Other(class.into()), message)
    }

    /// The same error with `$code`.
    #[must_use]
    pub fn with_code(mut self, code: i64) -> Self {
        self.code = code;
        self
    }

    /// `new ProcessFailedException($process)`: the exception, or the
    /// `InvalidArgumentException` its constructor throws when the process
    /// was successful.
    pub fn process_failed(process: &Process) -> Self {
        if process.is_successful() {
            return Self::invalid_argument(
                "Expected a failed process, but the given process was successful.",
            );
        }
        let exit_code = process.get_exit_code();
        let exit_code_text = process.get_exit_code_text();
        let mut error = format!(
            "The command \"{}\" failed.\n\nExit Code: {}({})\n\nWorking directory: {}",
            process.get_command_line(),
            exit_code.map_or_default(|c| c.to_string()),
            exit_code_text.unwrap_or_default(),
            process.get_working_directory().unwrap_or_default()
        );
        if !process.is_output_disabled() {
            let output = process.get_output().unwrap_or_default();
            let error_output = process.get_error_output().unwrap_or_default();
            let _ = write!(
                error,
                "\n\nOutput:\n================\n{output}\n\nError Output:\n================\n{error_output}"
            );
        }
        let mut exception = Self::new(Class::ProcessFailed, error);
        exception.process = Some(process.clone());
        exception
    }

    /// `new ProcessStartFailedException($process, $message)`, or the
    /// `InvalidArgumentException` its constructor throws when the process
    /// was started.
    pub fn process_start_failed(process: &Process, message: Option<&str>) -> Self {
        if process.is_started() {
            return Self::invalid_argument(
                "Expected a process that failed during startup, but the given process was started successfully.",
            );
        }
        let error = format!(
            "The command \"{}\" failed.\n\nWorking directory: {}\n\nError: {}",
            process.get_command_line(),
            process.get_working_directory().unwrap_or_default(),
            message.unwrap_or("unknown")
        );
        let mut exception = Self::new(Class::ProcessStartFailed, error);
        exception.process = Some(process.clone());
        exception
    }

    /// `new ProcessSignaledException($process)`.
    pub fn process_signaled(process: &Process) -> Self {
        let signal = process
            .get_term_signal()
            .map_or_else(|_| String::new(), |s| s.to_string());
        let mut exception = Self::new(
            Class::ProcessSignaled,
            format!("The process has been signaled with signal \"{signal}\"."),
        );
        exception.process = Some(process.clone());
        exception
    }

    /// `new ProcessTimedOutException($process, $timeoutType)`.
    pub fn process_timed_out(process: &Process, timeout_type: i64) -> Self {
        let mut exception = Self::new(Class::ProcessTimedOut, String::new());
        exception.process = Some(process.clone());
        exception.timeout_type = timeout_type;
        let timeout = match exception.get_exceeded_timeout() {
            Ok(timeout) => timeout.map_or_default(php_float),
            Err(error) => return error,
        };
        exception.message = format!(
            "The process \"{}\" exceeded the timeout of {timeout} seconds.",
            process.get_command_line()
        );
        exception
    }

    /// `new RunProcessFailedException($exception, $context)`: the message
    /// and code of the `ProcessFailedException`.
    pub fn run_process_failed(exception: &Self, context: RunProcessContext) -> Self {
        let mut error = Self::new(Class::RunProcessFailed, exception.message.clone());
        error.code = exception.code;
        error.context = Some(Arc::new(context));
        error
    }

    /// `RunProcessFailedException::$context`.
    pub fn context(&self) -> Option<&RunProcessContext> {
        self.context.as_deref()
    }

    pub const fn class(&self) -> &Class {
        &self.class
    }

    /// `$e::class`.
    pub fn class_name(&self) -> &str {
        self.class.name()
    }

    /// `$e->getMessage()`.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// `$e->getCode()`.
    pub const fn code(&self) -> i64 {
        self.code
    }

    /// `getProcess()` of `ProcessFailedException`,
    /// `ProcessSignaledException`, `ProcessStartFailedException` and
    /// `ProcessTimedOutException`.
    pub const fn get_process(&self) -> Option<&Process> {
        self.process.as_ref()
    }

    /// `ProcessSignaledException::getSignal()`.
    pub fn get_signal(&self) -> Option<i64> {
        self.process.as_ref().and_then(|p| p.get_term_signal().ok())
    }

    /// `ProcessTimedOutException::isGeneralTimeout()`.
    pub fn is_general_timeout(&self) -> bool {
        self.timeout_type == TYPE_GENERAL
    }

    /// `ProcessTimedOutException::isIdleTimeout()`.
    pub fn is_idle_timeout(&self) -> bool {
        self.timeout_type == TYPE_IDLE
    }

    /// `ProcessTimedOutException::getExceededTimeout()`: PHP's
    /// `\LogicException` for an unknown timeout type.
    pub fn get_exceeded_timeout(&self) -> Result<Option<f64>> {
        let process = self.process.as_ref();
        match self.timeout_type {
            TYPE_GENERAL => Ok(process.and_then(Process::get_timeout)),
            TYPE_IDLE => Ok(process.and_then(Process::get_idle_timeout)),
            other => Err(Self::other(
                "LogicException",
                format!("Unknown timeout type \"{other}\"."),
            )),
        }
    }

    /// `$e instanceof $class` for the component's classes, their PHP
    /// parents and `ExceptionInterface`.
    pub fn instance_of(&self, class: &str) -> bool {
        if class == self.class.name() || class == "Throwable" {
            return true;
        }
        if let Class::Other(_) = self.class {
            return false;
        }
        class == EXCEPTION_INTERFACE
            || class == "Exception"
            || self.class.ancestors().contains(&class)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class.name(), self.message)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

/// A float as PHP's `%s` (and string conversion) writes it: `0.1`, `60`.
pub(crate) fn php_float(value: f64) -> String {
    php_value::Value::Float(value)
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}
