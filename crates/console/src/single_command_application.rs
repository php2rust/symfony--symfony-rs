//! Port of Symfony\Component\Console\SingleCommandApplication.php: a
//! command that runs as an application of its own.
//!
//! PHP's subclass overrides `execute()` (and may override `configure()`
//! and the other hooks); here the subclass is a [`CommandHandler`] the
//! application's handler wraps ([`SingleCommandApplication::command`]).
//!
//! `run()` adds `$this` to a new application and runs it, while the
//! command is already running. A running command is borrowed here, so
//! the command's state is moved into the application's command for the
//! run and moved back after it: the application holds the same command,
//! not a copy.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console SingleCommandApplication.php

use std::sync::Arc;

use crate::application::{Application, ApplicationHandle, SharedCommand};
use crate::attribute::as_command::AsCommand;
use crate::command::command::{Command, CommandHandler};
use crate::command::invokable_command::Function;
use crate::command::signalable_command_interface::SignalableCommandInterface;
use crate::completion::completion_input::CompletionInput;
use crate::completion::suggestion::CompletionSuggestions;
use crate::exception::{ConsoleError, Result};
use crate::input::input::Input;
use crate::output::output::OutputInterface;

/// `SingleCommandApplication::class`.
pub const CLASS: &str = "Symfony\\Component\\Console\\SingleCommandApplication";

/// `class SingleCommandApplication extends Command`, with the subclass's
/// methods.
#[expect(clippy::struct_excessive_bools, reason = "upstream's properties")]
pub struct SingleCommandApplication {
    version: String,
    auto_exit: bool,
    running: bool,
    /// The subclass's methods; taken while the command runs inside its
    /// application.
    subclass: Option<Box<dyn CommandHandler>>,
}

impl std::fmt::Debug for SingleCommandApplication {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SingleCommandApplication")
            .field("version", &self.version)
            .field("auto_exit", &self.auto_exit)
            .field("running", &self.running)
            .finish_non_exhaustive()
    }
}

fn subclass_gone() -> ConsoleError {
    ConsoleError::Logic("The single command application is already running.".to_owned())
}

impl SingleCommandApplication {
    /// `new class extends SingleCommandApplication { ... }`: the command,
    /// with `subclass`'s methods.
    ///
    /// # Errors
    ///
    /// What the subclass's `configure()` throws.
    pub fn command(subclass: impl CommandHandler + 'static) -> Result<Command> {
        Command::with_handler(
            Self {
                version: "UNKNOWN".to_owned(),
                auto_exit: true,
                running: false,
                subclass: Some(Box::new(subclass)),
            },
            None,
        )
    }

    /// `setVersion($version)`.
    pub fn set_version(&mut self, version: &str) -> &mut Self {
        version.clone_into(&mut self.version);
        self
    }

    /// `setAutoExit($autoExit)`.
    pub fn set_auto_exit(&mut self, auto_exit: bool) -> &mut Self {
        self.auto_exit = auto_exit;
        self
    }

    fn subclass(&self) -> Option<&dyn CommandHandler> {
        self.subclass.as_deref()
    }

    fn subclass_mut(&mut self) -> Result<&mut Box<dyn CommandHandler>> {
        self.subclass.as_mut().ok_or_else(subclass_gone)
    }

    /// `run()` when it is not running yet: the command in an application
    /// of its own.
    fn run_application(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        // We use the command name as the application name
        let name = match command.get_name() {
            Some(name) if !name.is_empty() && name != "0" => name.to_owned(),
            _ => "UNKNOWN".to_owned(),
        };
        let mut application = Application::new(&name, &self.version);
        application.set_auto_exit(self.auto_exit);
        // Fix the usage of the command displayed with "--help"
        let argv0 = crate::env::server_argv()
            .ok()
            .and_then(|argv| argv.into_iter().next())
            .unwrap_or_default();
        command.set_name(&argv0)?;

        // $application->addCommand($this): the command, with this
        // handler's state, moves into the application while it runs.
        let placeholder = Command::new(None, None)?;
        let mut moved = std::mem::replace(command, placeholder);
        moved.set_handler(Box::new(Self {
            version: self.version.clone(),
            auto_exit: self.auto_exit,
            running: true,
            subclass: self.subclass.take(),
        }));
        let shared = SharedCommand::new(moved);

        let result = application
            .add_command(shared.clone())
            .and_then(|_| application.set_default_command(&argv0, true).map(|_| ()))
            .and_then(|()| application.run(input, output));
        drop(application);

        // finally: $this->running = false
        let mut moved = std::mem::replace(&mut *shared.lock(), Command::new(None, None)?);
        if let Some(handler) = moved.take_handler() {
            let handler: Box<dyn std::any::Any> = handler;
            if let Ok(handler) = handler.downcast::<Self>() {
                self.subclass = handler.subclass;
            }
        }
        *command = moved;
        result
    }
}

impl CommandHandler for SingleCommandApplication {
    fn class(&self) -> &str {
        self.subclass().map_or(CLASS, CommandHandler::class)
    }

    fn attribute(&self) -> Option<AsCommand> {
        self.subclass()?.attribute()
    }

    fn before_construct(&mut self, command: &mut Command) -> Result<()> {
        self.subclass_mut()?.before_construct(command)
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        self.subclass_mut()?.configure(command)
    }

    fn set_application(&mut self, application: Option<&ApplicationHandle>) {
        if let Some(subclass) = self.subclass.as_mut() {
            subclass.set_application(application);
        }
    }

    fn invoke(&self) -> Option<Function> {
        self.subclass()?.invoke()
    }

    fn overrides_execute(&self) -> bool {
        self.subclass()
            .is_some_and(CommandHandler::overrides_execute)
    }

    fn is_enabled(&self, command: &Command) -> bool {
        self.subclass().is_none_or(|s| s.is_enabled(command))
    }

    fn signalable(&self) -> Option<Arc<dyn SignalableCommandInterface>> {
        self.subclass()?.signalable()
    }

    fn properties(&self) -> Option<Arc<dyn std::any::Any + Send + Sync>> {
        self.subclass()?.properties()
    }

    fn initialize(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<()> {
        self.subclass_mut()?.initialize(command, input, output)
    }

    fn interact(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<()> {
        self.subclass_mut()?.interact(command, input, output)
    }

    /// `run($input, $output)`.
    fn run(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Option<Result<i64>> {
        if self.running {
            return None;
        }
        Some(self.run_application(command, input, output))
    }

    fn execute(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        self.subclass_mut()?.execute(command, input, output)
    }

    fn complete(
        &mut self,
        command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        self.subclass_mut()?.complete(command, input, suggestions)
    }
}
