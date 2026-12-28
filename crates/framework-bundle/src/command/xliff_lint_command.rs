//! Port of Symfony\Bundle\FrameworkBundle\Command\XliffLintCommand.php:
//! `lint:xliff` of the Translation component, which also finds the files of a
//! bundle (`@AcmeDemoBundle`): a path that is not a directory is located
//! by the application's kernel.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/XliffLintCommand.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::PhpString;
use php2rs_compatibility_tools::value::path::to_path;
use symfony_console::application::ApplicationHandle;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::exception::Result;
use symfony_console::input::input::Input;
use symfony_console::output::output::OutputInterface;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_translation::command::xliff_lint_command::{
    DirectoryWalk, XliffLintCommand as BaseLintCommand,
};

use super::{application_kernel, di_error};

/// The class name.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\XliffLintCommand";

/// The help text `configure()` appends to the parent's.
const BUNDLE_HELP: &str = "
Or find all files in a bundle:

  <info>%command.invocation% @AcmeDemoBundle</info>
";

/// `class XliffLintCommand extends BaseLintCommand`.
pub struct XliffLintCommand {
    parent: BaseLintCommand,
    application: Arc<Mutex<Option<ApplicationHandle>>>,
}

impl XliffLintCommand {
    /// `new XliffLintCommand()`.
    pub fn command() -> Result<Command> {
        let application: Arc<Mutex<Option<ApplicationHandle>>> = Arc::new(Mutex::new(None));

        let provider_application = Arc::clone(&application);
        let directory_iterator_provider = move |directory: &PhpString, default: &DirectoryWalk| {
            let mut directory = directory.clone();
            if !to_path(directory.as_bytes()).is_some_and(|path| path.is_dir()) {
                let application = provider_application
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone();
                let kernel = application_kernel(application.as_ref())?;
                directory = kernel
                    .locate_resource(&directory.to_string_lossy())
                    .map_err(|e| di_error(&e))?
                    .into();
            }

            default(&directory)
        };

        let is_readable_provider =
            |file_or_directory: &PhpString, default: &dyn Fn(&PhpString) -> bool| {
                file_or_directory.as_bytes().starts_with(b"@") || default(file_or_directory)
            };

        Command::with_handler(
            Self {
                parent: BaseLintCommand::new(
                    Some(Box::new(directory_iterator_provider)),
                    Some(Box::new(is_readable_provider)),
                    true,
                ),
                application,
            },
            None,
        )
    }
}

impl CommandHandler for XliffLintCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "lint:xliff",
            Some("Lint an XLIFF file and outputs encountered errors"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        self.parent.configure(command)?;

        let help = format!("{}{BUNDLE_HELP}", command.get_help());
        command.set_help(&help);
        Ok(())
    }

    fn set_application(&mut self, application: Option<&ApplicationHandle>) {
        *self
            .application
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = application.cloned();
        self.parent.set_application(application);
    }

    fn execute(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        self.parent.execute(command, input, output)
    }

    fn complete(
        &mut self,
        command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        self.parent.complete(command, input, suggestions)
    }
}

/// The constructor of the command for a container's class registry.
pub fn register_classes(registry: &mut ClassRegistry) {
    super::add_command(registry, CLASS, |_| XliffLintCommand::command());
}
