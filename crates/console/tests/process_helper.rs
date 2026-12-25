//! Port of `ProcessHelperTest`. `php` is a shell stand-in
//! (`tests/Fixtures/process/php`, `php.bat` on Windows), found in `PATH` as
//! on PHP's test run.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Tests/Helper/ProcessHelperTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_console::helper::debug_formatter_helper::DebugFormatterHelper;
use php2rs_rustfony_console::helper::helper_set::{HelperInterface, HelperSet};
use php2rs_rustfony_console::helper::process_helper::{ProcessCommand, ProcessHelper};
use php2rs_rustfony_console::output::output::{
    StreamOutput, VERBOSITY_DEBUG, VERBOSITY_NORMAL, VERBOSITY_VERBOSE, VERBOSITY_VERY_VERBOSE,
};
use rstest::rstest;
use symfony_process::Process;

/// Puts the directory of the `php` stand-in first in `PATH` (`putenv()`
/// of symfony-process's environment).
fn put_php_in_path() {
    let dir = format!("{}/tests/Fixtures/process", env!("CARGO_MANIFEST_DIR"));
    let path = symfony_process::env::getenv("PATH")
        .map_or_default(|p| String::from_utf8_lossy(&p).into_owned());
    let separator = if cfg!(windows) { ';' } else { ':' };
    let path = format!("{dir}{separator}{path}");
    symfony_process::env::putenv("PATH", Some(&path));
    // PHP's CLI has the variable in $_ENV too, which Process prefers
    symfony_process::env::set_env("PATH", Some(Value::string(path)));
}

/// The `$cmd` of a data set: `Process|string|array`.
enum Cmd {
    Shell(&'static str),
    Array(&'static [&'static str]),
    Process(Process),
    ProcessWithEnv(Process, &'static str, &'static str),
}

fn helper() -> ProcessHelper {
    let helper = ProcessHelper::new();
    helper.set_helper_set(&HelperSet::new(vec![(
        None,
        Arc::new(DebugFormatterHelper::new()) as Arc<dyn HelperInterface>,
    )]));
    helper
}

/// `getOutputStream($verbosity)`: a `StreamOutput` on `php://memory`,
/// not decorated.
fn get_output_stream(verbosity: i64) -> StreamOutput<Vec<u8>> {
    StreamOutput::new(Vec::new(), false, verbosity, Some(false), None)
}

/// `getOutput($output)`.
fn get_output(output: &mut StreamOutput<Vec<u8>>) -> String {
    String::from_utf8_lossy(output.get_stream()).into_owned()
}

/// `'php -r '.$PHP`.
const PHP_FROM_ENV: &str = if cfg!(windows) {
    "php -r \"!PHP!\""
} else {
    "php -r \"$PHP\""
};

const ERROR_CODE: &str = "php -r \"fwrite(STDERR, 'error message');usleep(50000);fwrite(STDOUT, 'out message');exit(252);\"";

#[rstest]
#[case::data_set_0(&[], true, Cmd::Shell("php -r \"echo 42;\""), VERBOSITY_VERBOSE, None)]
#[case::data_set_1(&[], true, Cmd::Shell("php -r \"echo 42;\""), VERBOSITY_VERY_VERBOSE, None)]
#[case::data_set_2(&["  OUT  42"], true, Cmd::Shell("php -r \"echo 42;\""), VERBOSITY_DEBUG, None)]
#[case::data_set_3(&["  OUT  <info>42</info>"], true, Cmd::Shell("php -r \"echo '<info>42</info>';\""), VERBOSITY_DEBUG, None)]
#[case::data_set_4(&[], false, Cmd::Shell("php -r \"syntax error\""), VERBOSITY_VERBOSE, None)]
#[case::data_set_5(&[], false, Cmd::Shell(ERROR_CODE), VERBOSITY_VERY_VERBOSE, None)]
#[case::data_set_6(&["  ERR  error message", "  OUT  out message"], false, Cmd::Shell(ERROR_CODE), VERBOSITY_DEBUG, None)]
#[case::data_set_7(&[], false, Cmd::Shell(ERROR_CODE), VERBOSITY_VERBOSE, Some("An error occurred"))]
#[case::data_set_8(&[], false, Cmd::Shell(ERROR_CODE), VERBOSITY_VERY_VERBOSE, Some("An error occurred"))]
#[case::data_set_9(&["  ERR  error message", "  OUT  out message"], false, Cmd::Shell("php -r \"fwrite(STDERR, 'error message');usleep(500000);fwrite(STDOUT, 'out message');exit(252);\""), VERBOSITY_DEBUG, Some("An error occurred"))]
#[case::data_set_10(&["  OUT  42"], true, Cmd::Array(&["php", "-r", "echo 42;"]), VERBOSITY_DEBUG, None)]
#[case::data_set_11(&["  OUT  42"], true, Cmd::Process(Process::from_shell_commandline("php -r \"echo 42;\"")), VERBOSITY_DEBUG, None)]
#[case::data_set_12(&["  OUT  42"], true, Cmd::Process(Process::new(["php", "-r", "echo 42;"])), VERBOSITY_DEBUG, None)]
#[case::data_set_13(&["  OUT  42"], true, Cmd::ProcessWithEnv(Process::from_shell_commandline(PHP_FROM_ENV), "PHP", "echo 42;"), VERBOSITY_DEBUG, None)]
#[case::data_set_14(&[], true, Cmd::Shell("php -r \"echo 42;\" C:\\\\"), VERBOSITY_VERY_VERBOSE, None)]
#[case::data_set_15(&[], false, Cmd::Shell("php -r \"exit(252);\""), VERBOSITY_VERBOSE, Some("Cannot write to C:\\"))]
fn testVariousProcessRuns(
    #[case] expected_output_lines: &[&str],
    #[case] successful: bool,
    #[case] cmd: Cmd,
    #[case] verbosity: i64,
    #[case] error: Option<&str>,
) {
    put_php_in_path();
    let (expected_command_line, cmd) = match cmd {
        Cmd::Shell(command) => (
            command.to_owned(),
            ProcessCommand::from(Process::from_shell_commandline(command)),
        ),
        Cmd::Array(command) => (
            Process::new(command.iter().copied()).get_command_line(),
            ProcessCommand::from(
                command
                    .iter()
                    .map(|part| (*part).to_owned())
                    .collect::<Vec<_>>(),
            ),
        ),
        Cmd::Process(process) => (process.get_command_line(), ProcessCommand::from(process)),
        Cmd::ProcessWithEnv(process, name, value) => {
            let mut env = PhpArray::new();
            env.insert(Key::from(name), Value::string(value));
            (
                process.get_command_line(),
                ProcessCommand::Process(process, env),
            )
        }
    };

    let helper = helper();
    let mut output_stream = get_output_stream(verbosity);
    helper
        .run(&mut output_stream, cmd, error, None, VERBOSITY_VERY_VERBOSE)
        .unwrap();

    let mut expected_lines = 1 + expected_output_lines.len();

    if VERBOSITY_VERY_VERBOSE <= verbosity {
        // the executed command and the result are displayed
        expected_lines += 2;
    }

    if error.is_some() {
        expected_lines += 1;
    }

    let contents = get_output(&mut output_stream);
    let mut output: Vec<&str> = contents.split('\n').collect();

    assert_eq!(expected_lines, output.len(), "{contents:?}");

    // remove the trailing newline
    output.pop();

    if let Some(error) = error {
        assert_eq!(Some(error), output.pop());
    }

    if VERBOSITY_VERY_VERBOSE <= verbosity {
        assert_eq!(format!("  RUN  {expected_command_line}"), output.remove(0));

        if successful {
            assert_eq!(Some("  RES  Command ran successfully"), output.pop());
        } else {
            assert_eq!(
                Some("  RES  252 Command did not run successfully"),
                output.pop()
            );
        }
    }

    if !expected_output_lines.is_empty() {
        let mut expected_output_lines = expected_output_lines.to_vec();
        expected_output_lines.sort_unstable();
        output.sort_unstable();

        assert_eq!(expected_output_lines, output);
    }
}

#[test]
fn testPassedCallbackIsExecuted() {
    put_php_in_path();
    let helper = helper();
    let mut output = get_output_stream(VERBOSITY_NORMAL);

    let mut executed = false;
    let mut callback = |_: &str, _: &[u8]| executed = true;

    helper
        .run(
            &mut output,
            ["php", "-r", "echo 42;"],
            None,
            Some(&mut callback),
            VERBOSITY_VERY_VERBOSE,
        )
        .unwrap();
    assert!(executed);
}
