//! Port of `RunProcessMessageHandlerTest`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/process Tests/Messenger/RunProcessMessageHandlerTest.php

use php2rs_rustfony_process::exception::Class;
use php2rs_rustfony_process::messenger::{RunProcessMessage, RunProcessMessageHandler};

/// `__DIR__` of upstream's test: the directory of this file.
fn dir() -> String {
    crate::support::tests_dir()
}

/// `basename(__FILE__)`.
const FILE: &str = "run_process_message_handler_test.rs";

/// The exit code of a command that is not found: 1 on Windows, 127 on
/// other systems.
const EXIT_CODE: i64 = if cfg!(windows) { 1 } else { 127 };

#[test]
fn testRunSuccessfulProcess() {
    let context = RunProcessMessageHandler
        .invoke(&RunProcessMessage::new(["ls"]).with_cwd(Some(&dir())))
        .unwrap();

    assert_eq!(vec!["ls".to_owned()], context.message.command);
    assert_eq!(Some(0), context.exit_code);
    assert!(context.output.unwrap_or_default().contains(FILE));
}

#[test]
fn testRunFailedProcess() {
    let Err(e) = RunProcessMessageHandler.invoke(&RunProcessMessage::new(["invalid"])) else {
        panic!("Exception not thrown");
    };
    assert_eq!(&Class::RunProcessFailed, e.class());
    let context = e.context().unwrap();
    assert_eq!(vec!["invalid".to_owned()], context.message.command);
    assert!(
        [None, Some(EXIT_CODE)].contains(&context.exit_code),
        "Exit code should be 1 on Windows, 127 on other systems, or null"
    );
}

#[test]
fn testRunSuccessfulProcessFromShellCommandline() {
    // Upstream greps "Test": its file is RunProcessMessageHandlerTest.php.
    let context = RunProcessMessageHandler
        .invoke(&RunProcessMessage::from_shell_commandline(
            "ls | grep test",
            Some(&dir()),
        ))
        .unwrap();

    assert_eq!(
        Some("ls | grep test"),
        context.message.command_line.as_deref()
    );
    assert_eq!(Some(0), context.exit_code);
    assert!(context.output.unwrap_or_default().contains(FILE));
}

#[test]
fn testRunFailedProcessFromShellCommandline() {
    let Err(e) = RunProcessMessageHandler
        .invoke(&RunProcessMessage::from_shell_commandline("invalid", None))
    else {
        panic!("Exception not thrown");
    };
    assert_eq!(&Class::RunProcessFailed, e.class());
    let context = e.context().unwrap();
    assert_eq!(Some("invalid"), context.message.command_line.as_deref());
    assert!(
        [None, Some(EXIT_CODE)].contains(&context.exit_code),
        "Exit code should be 1 on Windows, 127 on other systems, or null"
    );
}
