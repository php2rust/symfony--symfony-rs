//! Port of Symfony\Component\Runtime\Runner\Symfony\ConsoleApplicationRunner.php:
//! runs a console application, with the `--env` and `--no-debug` options
//! added when the runtime has a default environment.
//!
//! `SymfonyRuntime::getRunner()` does not make this runner yet: console
//! applications are not ported there (see [`crate::symfony_runtime`]).
//! Without an output, `Application::run()` writes to a new
//! `ConsoleOutput`, as PHP's does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/runtime Runner/Symfony/ConsoleApplicationRunner.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_console::application::Application;
use symfony_console::exception::ConsoleError;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::{InputOption, Shortcut, VALUE_NONE, VALUE_REQUIRED};
use symfony_console::output::console_output::ConsoleOutput;
use symfony_console::output::output::OutputInterface;

use crate::runtime_interface::{RunnerInterface, Throwable};

/// `ConsoleApplicationRunner`.
pub struct ConsoleApplicationRunner {
    application: Application,
    default_env: Option<String>,
    input: Input,
    output: Option<Box<dyn OutputInterface>>,
}

impl ConsoleApplicationRunner {
    /// `new ConsoleApplicationRunner($application, $defaultEnv, $input,
    /// $output)`.
    #[must_use]
    pub fn new(
        application: Application,
        default_env: Option<String>,
        input: Input,
        output: Option<Box<dyn OutputInterface>>,
    ) -> Self {
        Self {
            application,
            default_env,
            input,
            output,
        }
    }

    /// The application (`$this->application`).
    #[must_use]
    pub const fn application(&self) -> &Application {
        &self.application
    }

    /// The output given to the runner.
    pub fn output_mut(&mut self) -> Option<&mut (dyn OutputInterface + 'static)> {
        self.output.as_deref_mut()
    }

    /// Adds `--env` and `--no-debug` to the application's definition,
    /// unless it has them.
    fn add_options(&self, default_env: &str) -> Result<(), ConsoleError> {
        self.application.with_definition(|definition| {
            if !definition.has_option("env")
                && !definition.has_option("e")
                && !definition.has_shortcut("e")
            {
                definition.add_option(InputOption::new(
                    "--env",
                    Shortcut::One("-e"),
                    Some(VALUE_REQUIRED),
                    "The Environment name.",
                    Value::from(default_env),
                    SuggestedValues::None,
                )?)?;
            }

            if !definition.has_option("no-debug") {
                definition.add_option(InputOption::new(
                    "--no-debug",
                    Shortcut::None,
                    Some(VALUE_NONE),
                    "Switches off debug mode.",
                    Value::Null,
                    SuggestedValues::None,
                )?)?;
            }
            Ok(())
        })
    }
}

impl RunnerInterface for ConsoleApplicationRunner {
    fn run(&mut self) -> Result<i64, Throwable> {
        let error = |e: ConsoleError| Arc::new(e) as Throwable;
        if let Some(default_env) = self.default_env.clone() {
            self.add_options(&default_env).map_err(error)?;
        }

        if let Some(output) = self.output.as_deref_mut() {
            return self.application.run(&mut self.input, output).map_err(error);
        }
        let mut output = ConsoleOutput::default();
        self.application
            .run(&mut self.input, &mut output)
            .map_err(error)
    }
}
