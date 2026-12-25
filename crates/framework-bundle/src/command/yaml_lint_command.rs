//! Port of Symfony\Bundle\FrameworkBundle\Command\YamlLintCommand.php:
//! `lint:yaml` of the Yaml component, which also finds the files of a
//! bundle (`@AcmeDemoBundle`): a path that is not a directory is located
//! by the application's kernel.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/YamlLintCommand.php

use std::sync::{Arc, Mutex, PoisonError};

use php_value::PhpString;
use php_value::path::to_path;
use symfony_console::application::ApplicationHandle;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::exception::Result;
use symfony_console::input::input::Input;
use symfony_console::output::output::OutputInterface;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_yaml::Environment;
use symfony_yaml::command::lint_command::LintCommand as BaseLintCommand;

use super::{application_kernel, di_error};

/// The class name.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\YamlLintCommand";

/// The help text `configure()` appends to the parent's.
const BUNDLE_HELP: &str = "
Or find all files in a bundle:

  <info>php %command.full_name% @AcmeDemoBundle</info>
";

/// `class YamlLintCommand extends BaseLintCommand`.
pub struct YamlLintCommand {
    parent: BaseLintCommand,
    application: Arc<Mutex<Option<ApplicationHandle>>>,
}

impl YamlLintCommand {
    /// `new YamlLintCommand()`.
    pub fn command() -> Result<Command> {
        let application: Arc<Mutex<Option<ApplicationHandle>>> = Arc::new(Mutex::new(None));

        let provider_application = Arc::clone(&application);
        let directory_iterator_provider =
            move |directory: &PhpString,
                  default: &symfony_yaml::command::lint_command::DirectoryWalk| {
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
                    Arc::new(Environment::new()),
                    Some(Box::new(directory_iterator_provider)),
                    Some(Box::new(is_readable_provider)),
                ),
                application,
            },
            None,
        )
    }
}

impl CommandHandler for YamlLintCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "lint:yaml",
            Some("Lint a YAML file and outputs encountered errors"),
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
    super::add_command(registry, CLASS, |_| YamlLintCommand::command());
}
