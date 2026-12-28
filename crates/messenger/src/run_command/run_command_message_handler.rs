//! Port of Symfony\Component\Console\Messenger\RunCommandMessageHandler.php.
//!
//! The application's error comes back as a `ConsoleError`; one whose class
//! is messenger's own becomes that [`MessengerException`] again, so that a
//! recoverable or unrecoverable exception goes on unchanged, as upstream
//! rethrows it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Messenger/RunCommandMessageHandler.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use symfony_console::ConsoleError;
use symfony_console::application::Application;
use symfony_console::command::command::{FAILURE, SUCCESS};
use symfony_console::input::input::Input;
use symfony_console::output::output::BufferedOutput;

use super::{FailedWith, RunCommandContext, RunCommandFailedException, RunCommandMessage};
use crate::exception::{ExceptionClass, MessengerException, Throwable};

/// `RunCommandMessageHandler`.
pub struct RunCommandMessageHandler {
    application: Application,
}

impl std::fmt::Debug for RunCommandMessageHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RunCommandMessageHandler")
            .finish_non_exhaustive()
    }
}

impl RunCommandMessageHandler {
    /// `new RunCommandMessageHandler($application)`.
    pub const fn new(application: Application) -> Self {
        Self { application }
    }

    /// The application.
    pub const fn application(&self) -> &Application {
        &self.application
    }

    /// The application, to change.
    pub const fn application_mut(&mut self) -> &mut Application {
        &mut self.application
    }

    /// `__invoke($message)`.
    ///
    /// # Errors
    ///
    /// A [`RunCommandFailedException`] when the command threw, or failed
    /// and the message asks to throw on failure; a recoverable or
    /// unrecoverable messenger exception as the command threw it.
    pub fn invoke(&mut self, message: &RunCommandMessage) -> Result<RunCommandContext, Throwable> {
        let mut input =
            Input::string(&message.input).map_err(|error| throwable_of(error.into_thrown()))?;
        let mut output = BufferedOutput::new(None, false, None);

        let original_catch_exceptions = self.application.are_exceptions_caught();
        self.application
            .set_catch_exceptions(message.catch_exceptions);

        let ran = self.application.run(&mut input, &mut output);
        // finally
        self.application
            .set_catch_exceptions(original_catch_exceptions);

        let exit_code = match ran {
            Ok(exit_code) => exit_code,
            Err(error) => return Err(failed(error, message, &mut output)),
        };

        if message.throw_on_failure && SUCCESS != exit_code {
            return Err(Arc::new(RunCommandFailedException::new(
                FailedWith::Message(format!(
                    "Command \"{}\" exited with code \"{exit_code}\".",
                    message.input
                )),
                RunCommandContext::new(message.clone(), exit_code, output.fetch()),
            )));
        }

        Ok(RunCommandContext::new(
            message.clone(),
            exit_code,
            output.fetch(),
        ))
    }
}

/// `catch (UnrecoverableExceptionInterface|RecoverableExceptionInterface
/// $e) { throw $e; } catch (\Throwable $e) { throw new
/// RunCommandFailedException(...) }`.
fn failed(
    error: ConsoleError,
    message: &RunCommandMessage,
    output: &mut BufferedOutput,
) -> Throwable {
    let error = throwable_of(error.into_thrown());
    if error.is_a("Symfony\\Component\\Messenger\\Exception\\UnrecoverableExceptionInterface")
        || error.is_a("Symfony\\Component\\Messenger\\Exception\\RecoverableExceptionInterface")
    {
        return error;
    }
    Arc::new(RunCommandFailedException::new(
        FailedWith::Throwable(error),
        RunCommandContext::new(message.clone(), FAILURE, output.fetch()),
    ))
}

/// A thrown exception as a [`Throwable`]: messenger's own classes as
/// [`MessengerException`]s, any other as it is.
fn throwable_of(thrown: Thrown) -> Throwable {
    let Some(class) = ExceptionClass::from_fqcn(&thrown.class) else {
        return Arc::new(thrown);
    };
    let mut exception = MessengerException::new(class, thrown.message).with_code(thrown.code);
    if let Some(previous) = thrown.previous {
        exception = exception.with_previous(throwable_of(*previous));
    }
    Arc::new(exception)
}
