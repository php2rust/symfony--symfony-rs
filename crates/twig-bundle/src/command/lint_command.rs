//! Port of Symfony\Bundle\TwigBundle\Command\LintCommand.php: the
//! bridge's `lint:twig`, which also finds the templates of a bundle
//! (`@AcmeDemoBundle`): a file name that starts with `@` is located by the
//! application's kernel.
//!
//! The kernel is `FrameworkBundle`'s console application's (`getKernel()`),
//! which this crate reaches through the console's
//! [`ApplicationSubclass::kernel`](symfony_console::application::ApplicationSubclass::kernel).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle Command/LintCommand.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::Thrown;
use symfony_console::application::ApplicationHandle;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::input::Input;
use symfony_console::output::output::OutputInterface;
use symfony_http_kernel::kernel::KernelInterface;
use symfony_twig_bridge::command::LintCommand as BaseLintCommand;
use symfony_twig_bridge::service::EnvironmentObject;

/// `LintCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\TwigBundle\\Command\\LintCommand";

/// The help text `configure()` appends to the parent's.
const BUNDLE_HELP: &str = "
Or all template files in a bundle:

  <info>%command.invocation% @AcmeDemoBundle</info>
";

/// The application the command was added to.
type SharedApplication = Arc<Mutex<Option<ApplicationHandle>>>;

/// `final class LintCommand extends BaseLintCommand`.
pub struct LintCommand {
    parent: BaseLintCommand,
    application: SharedApplication,
}

impl LintCommand {
    /// `new LintCommand($twig, $namePatterns)` as a console command.
    ///
    /// # Errors
    ///
    /// What configuring the command throws.
    pub fn command(
        twig: Arc<EnvironmentObject>,
        name_patterns: Option<Vec<String>>,
    ) -> Result<Command> {
        let application: SharedApplication = Arc::new(Mutex::new(None));
        let find_application = Arc::clone(&application);
        let parent = BaseLintCommand::new(twig, name_patterns).with_find_files(Box::new(
            move |filename: &str, parent: &dyn Fn(&str) -> Result<Vec<String>>| {
                if filename.starts_with('@') {
                    let application = find_application
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .clone();
                    let located = application_kernel(application.as_ref())?
                        .locate_resource(filename)
                        .map_err(|e| ConsoleError::Other {
                            class: e.class(),
                            message: e.message(),
                        })?;
                    return parent(&located);
                }
                parent(filename)
            },
        ));
        Command::with_handler(
            Self {
                parent,
                application,
            },
            None,
        )
    }
}

/// `$this->getApplication()->getKernel()`: PHP's `\Error` without an
/// application, or for one that is not `FrameworkBundle`'s.
fn application_kernel(application: Option<&ApplicationHandle>) -> Result<Arc<dyn KernelInterface>> {
    let Some(application) = application else {
        return Err(ConsoleError::Thrown(Thrown::new(
            "Error",
            "Call to a member function getKernel() on null",
            0,
        )));
    };
    application
        .application()
        .subclass()
        .and_then(|subclass| subclass.kernel())
        .and_then(|kernel| kernel.downcast::<Arc<dyn KernelInterface>>().ok())
        .map(|kernel| *kernel)
        .ok_or_else(|| {
            ConsoleError::Thrown(Thrown::new(
                "Error",
                "Call to undefined method Symfony\\Component\\Console\\Application::getKernel()",
                0,
            ))
        })
}

impl CommandHandler for LintCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        self.parent.attribute()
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
