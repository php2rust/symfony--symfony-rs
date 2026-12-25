//! Port of Symfony\Component\Console\Helper\ProcessHelper.php: runs an
//! external program with symfony/process and shows the run on the
//! output (`DebugFormatterHelper`).
//!
//! The process callbacks of symfony-process run on the thread that reads
//! the pipes and must be `'static`. The helper waits for the process on
//! a scoped thread and gets the output chunks through a channel: it
//! writes them to the output and gives them to the caller's callback on
//! the calling thread, in the order they came, while the program runs.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Helper/ProcessHelper.php

use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_process::Process;

use super::debug_formatter_helper::DebugFormatterHelper;
use super::helper_set::{HelperInterface, HelperSet};
use crate::exception::{ConsoleError, Result};
use crate::formatter::output_formatter::OutputFormatter;
use crate::output::output::OutputInterface;

/// The command that `run()` takes: PHP's `array|Process $cmd`.
#[derive(Debug, Clone)]
pub enum ProcessCommand {
    /// `[$binary, ...$arguments]`.
    Command(Vec<String>),
    /// `$process`, or `[$process, ...$env]`: the environment of the run.
    Process(Process, PhpArray),
}

impl From<Process> for ProcessCommand {
    fn from(process: Process) -> Self {
        Self::Process(process, PhpArray::new())
    }
}

impl From<Vec<String>> for ProcessCommand {
    fn from(command: Vec<String>) -> Self {
        Self::Command(command)
    }
}

impl<const N: usize> From<[&str; N]> for ProcessCommand {
    fn from(command: [&str; N]) -> Self {
        Self::Command(command.iter().map(|part| (*part).to_owned()).collect())
    }
}

/// A callback of the caller: `(type, buffer)`, with `type` `"out"` or
/// `"err"`.
pub type ProcessCallback<'a, 'c> = &'a mut (dyn FnMut(&str, &[u8]) + 'c);

/// What `run_with()` gives each output chunk to.
type ChunkHandler<'a> = &'a mut dyn FnMut(&str, &[u8]) -> Result<()>;

/// What `setHelperSet()` gave: the set's `debug_formatter` helper.
#[derive(Default)]
enum Formatter {
    /// No helper set: PHP calls `get()` on `null`.
    #[default]
    NoHelperSet,
    /// The set has no `debug_formatter` helper.
    Missing,
    Helper(Arc<dyn HelperInterface>),
}

/// `ProcessHelper`.
#[derive(Default)]
pub struct ProcessHelper {
    formatter: Mutex<Formatter>,
}

impl std::fmt::Debug for ProcessHelper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProcessHelper").finish_non_exhaustive()
    }
}

/// A symfony/process error as the exception PHP throws.
pub(crate) fn process_error(error: &symfony_process::Error) -> ConsoleError {
    ConsoleError::Other {
        class: error.class_name().to_owned(),
        message: error.message().to_owned(),
    }
}

/// `escapeString($str)`.
fn escape_string(string: &str) -> String {
    OutputFormatter::escape_trailing_backslash(&string.replace('<', "\\<"))
}

/// `spl_object_id($process)`.
fn object_id(process: &Process) -> String {
    process.object_id().to_string()
}

impl ProcessHelper {
    pub fn new() -> Self {
        Self::default()
    }

    /// `$this->getHelperSet()->get('debug_formatter')`.
    fn formatter(&self) -> Result<Arc<dyn HelperInterface>> {
        match &*self
            .formatter
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
        {
            Formatter::NoHelperSet => Err(ConsoleError::Other {
                class: "Error".to_owned(),
                message: "Call to a member function get() on null".to_owned(),
            }),
            Formatter::Missing => Err(ConsoleError::InvalidArgument(
                "The helper \"debug_formatter\" is not defined.".to_owned(),
            )),
            Formatter::Helper(helper) => Ok(helper.clone()),
        }
    }

    /// `run($output, $cmd, $error, $callback, $verbosity)`: runs the
    /// command and shows it when `verbosity` (PHP's default:
    /// `VERBOSITY_VERY_VERBOSE`) is shown by the output.
    pub fn run(
        &self,
        output: &mut dyn OutputInterface,
        cmd: impl Into<ProcessCommand>,
        error: Option<&str>,
        callback: Option<ProcessCallback<'_, '_>>,
        verbosity: i64,
    ) -> Result<Process> {
        let has_error_output = output.get_error_output().is_some();
        let output = if has_error_output {
            output
                .get_error_output()
                .ok_or_else(|| ConsoleError::Logic("no error output".to_owned()))?
        } else {
            output
        };

        let formatter = self.formatter()?;
        let formatter = debug_formatter(&formatter)?;

        let (process, env) = match cmd.into() {
            ProcessCommand::Command(command) if !command.is_empty() => {
                (Process::new(command), PhpArray::new())
            }
            ProcessCommand::Process(process, env) => (process, env),
            ProcessCommand::Command(_) => {
                return Err(ConsoleError::InvalidArgument(
                    "Invalid command provided to \"Symfony\\Component\\Console\\Helper\\ProcessHelper::run()\": the command should be an array whose first element is either the path to the binary to run or a \"Process\" object.".to_owned(),
                ));
            }
        };

        if verbosity <= output.get_verbosity() {
            output.write(&formatter.start(
                &object_id(&process),
                &escape_string(&process.get_command_line()),
                "RUN",
            ))?;
        }

        if output.is_debug() {
            let mut wrapped = self.wrap_callback(&mut *output, &process, callback)?;
            run_with(&process, env, Some(&mut wrapped))?;
        } else if let Some(callback) = callback {
            let mut callback = |kind: &str, buffer: &[u8]| -> Result<()> {
                callback(kind, buffer);
                Ok(())
            };
            run_with(&process, env, Some(&mut callback))?;
        } else {
            run_with(&process, env, None)?;
        }

        if verbosity <= output.get_verbosity() {
            let message = if process.is_successful() {
                "Command ran successfully".to_owned()
            } else {
                format!(
                    "{} Command did not run successfully",
                    process
                        .get_exit_code()
                        .map_or_default(|code| code.to_string())
                )
            };
            output.write(&formatter.stop(
                &object_id(&process),
                &message,
                process.is_successful(),
                "RES",
            ))?;
        }

        if !process.is_successful()
            && let Some(error) = error
        {
            output.writeln(&format!("<error>{}</error>", escape_string(error)))?;
        }

        Ok(process)
    }

    /// `mustRun($output, $cmd, $error, $callback, $verbosity)`: `run()`,
    /// then a `ProcessFailedException` when the process failed.
    pub fn must_run(
        &self,
        output: &mut dyn OutputInterface,
        cmd: impl Into<ProcessCommand>,
        error: Option<&str>,
        callback: Option<ProcessCallback<'_, '_>>,
        verbosity: i64,
    ) -> Result<Process> {
        let process = self.run(output, cmd, error, callback, verbosity)?;

        if !process.is_successful() {
            return Err(process_error(&symfony_process::Error::process_failed(
                &process,
            )));
        }

        Ok(process)
    }

    /// `wrapCallback($output, $process, $callback)`: a callback that shows
    /// each output chunk, then calls `callback`.
    pub fn wrap_callback<'a, 'o: 'a, 'c: 'a>(
        &self,
        output: &'a mut (dyn OutputInterface + 'o),
        process: &Process,
        mut callback: Option<ProcessCallback<'a, 'c>>,
    ) -> Result<impl FnMut(&str, &[u8]) -> Result<()> + 'a> {
        let has_error_output = output.get_error_output().is_some();
        let output = if has_error_output {
            output
                .get_error_output()
                .ok_or_else(|| ConsoleError::Logic("no error output".to_owned()))?
        } else {
            output
        };

        let formatter = self.formatter()?;
        // Fails like the formatter calls of PHP's closure, but now.
        debug_formatter(&formatter)?;
        let id = object_id(process);

        Ok(move |kind: &str, buffer: &[u8]| -> Result<()> {
            let formatter = debug_formatter(&formatter)?;
            output.write(&formatter.progress(
                &id,
                &escape_string(&String::from_utf8_lossy(buffer)),
                kind == symfony_process::process::ERR,
                "OUT",
                "ERR",
            ))?;

            if let Some(callback) = callback.as_mut() {
                callback(kind, buffer);
            }
            Ok(())
        })
    }
}

/// The helper as a `DebugFormatterHelper`: PHP calls its methods on
/// whatever the set gives for `debug_formatter`.
fn debug_formatter(helper: &Arc<dyn HelperInterface>) -> Result<&DebugFormatterHelper> {
    helper
        .downcast_ref::<DebugFormatterHelper>()
        .ok_or_else(|| ConsoleError::Other {
            class: "Error".to_owned(),
            message: format!("Call to undefined method {}::start()", helper.get_name()),
        })
}

/// `$process->run($callback, $env)`: the process is waited for on a
/// scoped thread; its output chunks come back through a channel and go
/// to `callback` on this thread.
pub(crate) fn run_with(
    process: &Process,
    env: PhpArray,
    callback: Option<ChunkHandler<'_>>,
) -> Result<i64> {
    let Some(callback) = callback else {
        return process.run_with(None, env).map_err(|e| process_error(&e));
    };

    let (sender, receiver) = mpsc::channel::<(String, Vec<u8>)>();
    let forward: symfony_process::Callback = Box::new(move |kind, buffer| {
        // The receiver is gone only when the helper gave up after an
        // output error: the chunk is not shown.
        let _ = sender.send((kind.to_owned(), buffer.to_vec()));
        Ok(true)
    });
    process
        .start_with(Some(forward), env)
        .map_err(|e| process_error(&e))?;

    std::thread::scope(|scope| {
        let waiter = scope.spawn(|| process.wait());
        let mut result = Ok(());
        loop {
            match receiver.recv_timeout(Duration::from_millis(10)) {
                Ok((kind, buffer)) => {
                    if result.is_ok() {
                        result = callback(&kind, &buffer);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    if waiter.is_finished() {
                        break;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        // What came after the last wait.
        while let Ok((kind, buffer)) = receiver.try_recv() {
            if result.is_ok() {
                result = callback(&kind, &buffer);
            }
        }
        let exit_code = waiter
            .join()
            .map_err(|_| ConsoleError::Logic("the process waiter panicked".to_owned()))?
            .map_err(|e| process_error(&e))?;
        result.map(|()| exit_code)
    })
}

impl HelperInterface for ProcessHelper {
    fn get_name(&self) -> &'static str {
        "process"
    }

    fn set_helper_set(&self, helper_set: &HelperSet) {
        *self
            .formatter
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = match helper_set.get("debug_formatter") {
            Ok(helper) => Formatter::Helper(helper),
            Err(_) => Formatter::Missing,
        };
    }
}
