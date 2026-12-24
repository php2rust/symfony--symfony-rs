//! Port of Symfony\Component\VarDumper\Tests\Command\ServerDumpCommandTest.php
//! (console's `var-dumper` feature).
//!
//! The PHPUnit stub of `DumpServer` is a server that is never started.
//!
//! Upstream: symfony/var-dumper Tests/Command/ServerDumpCommandTest.php

use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::tester::command_completion_tester::CommandCompletionTester;
use php2rs_rustfony_console::var_dumper::server_dump_command::ServerDumpCommand;
use rstest::rstest;
use symfony_var_dumper::server::dump_server::DumpServer;

#[rstest]
#[case::option_format(&["--format", ""], &["cli", "html"])]
fn testComplete(
    #[case] input: &[&str],
    #[case] expected_suggestions: &[&str],
) -> Result<(), ConsoleError> {
    let command =
        ServerDumpCommand::command(DumpServer::new("tcp://127.0.0.1:9912", None), Vec::new())?;
    let tester = CommandCompletionTester::new(command);
    let suggestions = tester.complete(input)?;
    assert_eq!(expected_suggestions, suggestions.as_slice());
    Ok(())
}
