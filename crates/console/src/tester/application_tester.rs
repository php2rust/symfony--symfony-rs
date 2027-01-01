//! Port of Symfony\Component\Console\Tester\ApplicationTester.php and the
//! parts of Tester/TesterTrait.php it uses: runs an application with an
//! `ArrayInput` and an output in memory, and keeps what it wrote.
//!
//! The streams are `php://memory`: shared buffers the tester reads after
//! the run. With `capture_stderr_separately` the output is a
//! `ConsoleOutput` whose error output is a second buffer; the error
//! output gets a copy of the output's formatter (PHP shares the object). Not ported: the
//! PHPUnit constraints (`assertCommandIsSuccessful()` is
//! `get_status_code()`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Tester/ApplicationTester.php Tester/TesterTrait.php

use std::io::Write;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::PhpArray;

use super::command_tester::CommandTester;
use super::normalized;
use crate::application::Application;
use crate::env;
use crate::exception::{ConsoleError, Result};
use crate::input::input::Input;
use crate::output::console_output::ConsoleOutput;
use crate::output::output::{OutputInterface, StreamOutput, VERBOSITY_NORMAL};

/// A `php://memory` stream that the tester reads after the run.
#[derive(Clone, Default)]
pub struct MemoryStream(Arc<Mutex<Vec<u8>>>);

impl MemoryStream {
    /// `stream_get_contents()` after `rewind()`.
    pub fn contents(&self) -> String {
        let bytes = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

impl Write for MemoryStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// `run()`'s options.
#[derive(Debug, Clone, Copy, Default)]
pub struct RunOptions {
    /// `interactive`: sets the input interactive flag.
    pub interactive: Option<bool>,
    /// `decorated`: sets the output decorated flag.
    pub decorated: Option<bool>,
    /// `verbosity`: sets the output verbosity flag.
    pub verbosity: Option<i64>,
    /// `capture_stderr_separately`: make output of stdOut and stdErr
    /// separately available.
    pub capture_stderr_separately: bool,
}

/// `ApplicationTester`.
pub struct ApplicationTester {
    application: Application,
    input: Option<Input>,
    output: Option<Box<dyn OutputInterface + Send>>,
    stdout: MemoryStream,
    stderr: Option<MemoryStream>,
    status_code: Option<i64>,
    inputs: Vec<String>,
}

impl ApplicationTester {
    /// `new ApplicationTester($application)`.
    pub fn new(application: Application) -> Self {
        Self {
            application,
            input: None,
            output: None,
            stdout: MemoryStream::default(),
            stderr: None,
            status_code: None,
            inputs: Vec::new(),
        }
    }

    /// The application, as the test holds it.
    pub fn application(&mut self) -> &mut Application {
        &mut self.application
    }

    /// `setInputs($inputs)`: the answers to the questions, in order.
    pub fn set_inputs<S: Into<String>>(
        &mut self,
        inputs: impl IntoIterator<Item = S>,
    ) -> &mut Self {
        self.inputs = inputs.into_iter().map(Into::into).collect();
        self
    }

    /// `run($input, $options)`: executes the application, and returns
    /// the command exit code.
    pub fn run(&mut self, input: PhpArray, options: RunOptions) -> Result<i64> {
        let mut input = Input::array(input, None)?;
        if let Some(interactive) = options.interactive {
            input.set_interactive(interactive);
        }

        if !self.inputs.is_empty() {
            input.set_stream(CommandTester::create_stream(&self.inputs)?);
        }

        let mut output = self.init_output(options);

        // Temporarily clear SHELL_VERBOSITY to prevent Application::configureIO
        // from overriding the interactive and verbosity settings set above
        let prev_shell_verbosity = (
            env::getenv("SHELL_VERBOSITY"),
            env::env("SHELL_VERBOSITY"),
            env::server("SHELL_VERBOSITY"),
        );
        env::putenv("SHELL_VERBOSITY", None);
        env::set_env("SHELL_VERBOSITY", None);
        env::set_server("SHELL_VERBOSITY", None);

        let result = self.application.run(&mut input, &mut *output);

        if let Some(value) = &prev_shell_verbosity.0 {
            env::putenv("SHELL_VERBOSITY", Some(value));
        }
        if let Some(value) = &prev_shell_verbosity.1 {
            env::set_env("SHELL_VERBOSITY", Some(value));
        }
        if let Some(value) = &prev_shell_verbosity.2 {
            env::set_server("SHELL_VERBOSITY", Some(value));
        }

        self.input = Some(input);
        self.output = Some(output);
        let status = result?;
        self.status_code = Some(status);
        Ok(status)
    }

    /// `initOutput($options)`.
    fn init_output(&mut self, options: RunOptions) -> Box<dyn OutputInterface + Send> {
        self.stdout = MemoryStream::default();
        if !options.capture_stderr_separately {
            self.stderr = None;
            let mut output = StreamOutput::new(
                Box::new(self.stdout.clone()) as Box<dyn Write + Send>,
                false,
                VERBOSITY_NORMAL,
                None,
                None,
            );
            if let Some(decorated) = options.decorated {
                output.set_decorated(decorated);
            }
            if let Some(verbosity) = options.verbosity {
                output.set_verbosity(verbosity);
            }
            return Box::new(output);
        }

        let mut output = ConsoleOutput::with_streams(
            (Box::new(self.stdout.clone()), false),
            (Box::new(std::io::sink()), false),
            options.verbosity.unwrap_or(VERBOSITY_NORMAL),
            options.decorated,
            None,
        );

        let stderr = MemoryStream::default();
        let mut error_output = StreamOutput::new(
            Box::new(stderr.clone()) as Box<dyn Write + Send>,
            false,
            VERBOSITY_NORMAL,
            None,
            Some(output.get_formatter().clone()),
        );
        error_output.set_verbosity(output.get_verbosity());
        error_output.set_decorated(output.is_decorated());
        output.set_error_output(Box::new(error_output));

        self.stderr = Some(stderr);
        Box::new(output)
    }

    /// `getDisplay($normalize)`: with `$normalize`, each `PHP_EOL` as
    /// `"\n"`.
    pub fn get_display(&self, normalize: bool) -> Result<String> {
        if self.output.is_none() {
            return Err(ConsoleError::Other {
                class: "RuntimeException".to_owned(),
                message: "Output not initialized, did you execute the command before requesting the display?".to_owned(),
            });
        }
        Ok(normalized(self.stdout.contents(), normalize))
    }

    /// `getErrorOutput($normalize)`.
    pub fn get_error_output(&self, normalize: bool) -> Result<String> {
        let Some(stderr) = &self.stderr else {
            return Err(ConsoleError::Other {
                class: "LogicException".to_owned(),
                message: "The error output is not available when the tester is run without \"capture_stderr_separately\" option set.".to_owned(),
            });
        };
        Ok(normalized(stderr.contents(), normalize))
    }

    /// `getInput()`.
    pub fn get_input(&self) -> Option<&Input> {
        self.input.as_ref()
    }

    /// `getOutput()`.
    pub fn get_output(&mut self) -> Option<&mut (dyn OutputInterface + Send + 'static)> {
        self.output.as_deref_mut()
    }

    /// `getStatusCode()`.
    pub fn get_status_code(&self) -> Result<i64> {
        self.status_code.ok_or_else(|| ConsoleError::Other {
            class: "RuntimeException".to_owned(),
            message: "Status code not initialized, did you execute the command before requesting the status code?".to_owned(),
        })
    }
}

impl From<Application> for ApplicationTester {
    fn from(application: Application) -> Self {
        Self::new(application)
    }
}
