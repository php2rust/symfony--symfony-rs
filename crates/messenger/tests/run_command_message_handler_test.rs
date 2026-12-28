//! Port of `RunCommandMessageHandlerTest` (symfony/console).
//!
//! Upstream: symfony/console Tests/Messenger/RunCommandMessageHandlerTest.php

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_rustfony_messenger::exception::{Throwable, ThrowableInterface, downcast};
use php2rs_rustfony_messenger::run_command::{
    RunCommandContext, RunCommandFailedException, RunCommandMessage, RunCommandMessageHandler,
};
use symfony_console::ConsoleError;
use symfony_console::application::{Application, SharedCommand};
use symfony_console::command::command::{Code, Command};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input_option::{Shortcut, VALUE_REQUIRED};

type R = Result<(), ConsoleError>;

/// `new class extends Command`: writes "some message", then throws or
/// exits as its options ask.
fn test_command() -> Result<SharedCommand, ConsoleError> {
    let mut command = Command::new(Some("test:command"), None)?;
    command
        .add_option(
            "throw",
            Shortcut::None,
            None,
            "",
            Value::Null,
            SuggestedValues::None,
        )?
        .add_option(
            "throw-unrecoverable",
            Shortcut::None,
            None,
            "",
            Value::Null,
            SuggestedValues::None,
        )?
        .add_option(
            "throw-recoverable",
            Shortcut::None,
            None,
            "",
            Value::Null,
            SuggestedValues::None,
        )?
        .add_option(
            "exit",
            Shortcut::None,
            Some(VALUE_REQUIRED),
            "0",
            Value::Null,
            SuggestedValues::None,
        )?;
    command.set_code(Code::closure(|input, output| {
        output.write("some message")?;

        if input.get_option("throw-unrecoverable")?.is_truthy() {
            return Err(ConsoleError::Thrown(Thrown::new(
                "Symfony\\Component\\Messenger\\Exception\\UnrecoverableMessageHandlingException",
                "Unrecoverable exception message",
                0,
            )));
        }

        if input.get_option("throw-recoverable")?.is_truthy() {
            return Err(ConsoleError::Thrown(Thrown::new(
                "Symfony\\Component\\Messenger\\Exception\\RecoverableMessageHandlingException",
                "Recoverable exception message",
                0,
            )));
        }

        if input.get_option("throw")?.is_truthy() {
            return Err(ConsoleError::Thrown(Thrown::new(
                "RuntimeException",
                "exception message",
                0,
            )));
        }

        // (int) $input->getOption('exit')
        Ok(php2rs_compatibility_tools::value::numeric::int_cast(
            &input.get_option("exit")?,
        ))
    }));
    Ok(SharedCommand::new(command))
}

/// `createApplicationWithCommand()`.
fn create_application_with_command() -> Result<Application, ConsoleError> {
    let mut application = Application::default();
    application.set_auto_exit(false);
    application.add_commands(vec![test_command()?])?;
    Ok(application)
}

/// The `RunCommandFailedException` thrown.
fn failed(error: &Throwable) -> &RunCommandFailedException {
    downcast::<RunCommandFailedException>(error).expect("RunCommandFailedException")
}

fn invoke(
    message: &RunCommandMessage,
) -> Result<Result<RunCommandContext, Throwable>, ConsoleError> {
    let mut handler = RunCommandMessageHandler::new(create_application_with_command()?);
    Ok(handler.invoke(message))
}

#[test]
fn testExecutesCommand() -> R {
    let context = invoke(&RunCommandMessage::command("test:command"))?.expect("context");

    assert_eq!(0, context.exit_code);
    assert!(context.output.contains("some message"));
    Ok(())
}

#[test]
fn testExecutesCommandThatThrowsException() -> R {
    let error = invoke(&RunCommandMessage::command("test:command --throw"))?
        .expect_err("Exception not thrown.");
    let e = failed(&error);

    assert_eq!(1, e.context.exit_code);
    assert!(e.context.output.contains("some message"));
    assert!(e.previous().expect("previous").is_a("RuntimeException"));
    assert_eq!("exception message", e.message().to_string_lossy());
    Ok(())
}

#[test]
fn testExecutesCommandThatCatchesThrownException() -> R {
    let context = invoke(&RunCommandMessage::new(
        "test:command --throw -v",
        false,
        true,
    ))?
    .expect("context");

    assert_eq!(1, context.exit_code);
    assert!(context.output.contains("[RuntimeException]"));
    assert!(context.output.contains("exception message"));
    Ok(())
}

#[test]
fn testThrowOnNonSuccess() -> R {
    let error = invoke(&RunCommandMessage::command("test:command --exit=1"))?
        .expect_err("Exception not thrown.");
    let e = failed(&error);

    assert_eq!(1, e.context.exit_code);
    assert!(e.context.output.contains("some message"));
    assert_eq!(
        "Command \"test:command --exit=1\" exited with code \"1\".",
        e.message().to_string_lossy()
    );
    assert!(e.previous().is_none());
    Ok(())
}

#[test]
fn testExecutesCommandThatThrownUnrecoverableException() -> R {
    let e = invoke(&RunCommandMessage::command(
        "test:command --throw-unrecoverable",
    ))?
    .expect_err("Exception not thrown.");

    assert!(e.is_a("Symfony\\Component\\Messenger\\Exception\\UnrecoverableExceptionInterface"));
    assert_eq!(
        "Unrecoverable exception message",
        e.message().to_string_lossy()
    );
    assert!(e.previous().is_none());
    Ok(())
}

#[test]
fn testExecutesCommandThatThrownRecoverableException() -> R {
    let e = invoke(&RunCommandMessage::command(
        "test:command --throw-recoverable",
    ))?
    .expect_err("Exception not thrown.");

    assert!(e.is_a("Symfony\\Component\\Messenger\\Exception\\RecoverableExceptionInterface"));
    assert_eq!(
        "Recoverable exception message",
        e.message().to_string_lossy()
    );
    assert!(e.previous().is_none());
    Ok(())
}

#[test]
fn testCatchExceptionsIsRestored() -> R {
    let mut application = create_application_with_command()?;
    application.set_catch_exceptions(true);

    let mut handler = RunCommandMessageHandler::new(application);
    handler
        .invoke(&RunCommandMessage::command("test:command"))
        .expect("context");

    assert!(handler.application().are_exceptions_caught());
    Ok(())
}

#[test]
fn testCatchExceptionsIsRestoredWhenCommandFails() -> R {
    let mut application = create_application_with_command()?;
    application.set_catch_exceptions(true);

    let mut handler = RunCommandMessageHandler::new(application);

    let _ = handler.invoke(&RunCommandMessage::command("test:command --throw"));

    assert!(handler.application().are_exceptions_caught());
    Ok(())
}
