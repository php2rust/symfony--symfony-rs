//! Upstream: symfony/process Tests/ProcessFailedExceptionTest.php
//!
//! The PHPUnit mocks of `Process` are `ProcessOverrides` that count their
//! calls (`expects($this->once())`, `never()`).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_rustfony_process::process::ProcessOverrides;
use php2rs_rustfony_process::{Error, Process};

#[expect(clippy::struct_excessive_bools, reason = "the mocked answers")]
#[derive(Default)]
struct MockProcess {
    successful: bool,
    output_disabled: bool,
    working_directory: String,
    calls: [AtomicUsize; 7],
}

const IS_SUCCESSFUL: usize = 0;
const GET_OUTPUT: usize = 1;
const GET_ERROR_OUTPUT: usize = 2;
const GET_EXIT_CODE: usize = 3;
const GET_EXIT_CODE_TEXT: usize = 4;
const IS_OUTPUT_DISABLED: usize = 5;
const GET_WORKING_DIRECTORY: usize = 6;

impl MockProcess {
    fn called(&self, method: usize) {
        self.calls[method].fetch_add(1, Ordering::SeqCst);
    }

    fn calls(&self, method: usize) -> usize {
        self.calls[method].load(Ordering::SeqCst)
    }
}

impl ProcessOverrides for MockProcess {
    fn is_successful(&self) -> Option<bool> {
        self.called(IS_SUCCESSFUL);
        Some(self.successful)
    }

    fn get_output(&self) -> Option<String> {
        self.called(GET_OUTPUT);
        Some("Command output".to_owned())
    }

    fn get_error_output(&self) -> Option<String> {
        self.called(GET_ERROR_OUTPUT);
        Some("FATAL: Unexpected error".to_owned())
    }

    fn get_exit_code(&self) -> Option<Option<i64>> {
        self.called(GET_EXIT_CODE);
        Some(Some(1))
    }

    fn get_exit_code_text(&self) -> Option<Option<String>> {
        self.called(GET_EXIT_CODE_TEXT);
        Some(Some("General error".to_owned()))
    }

    fn is_output_disabled(&self) -> Option<bool> {
        self.called(IS_OUTPUT_DISABLED);
        Some(self.output_disabled)
    }

    fn get_working_directory(&self) -> Option<Option<String>> {
        self.called(GET_WORKING_DIRECTORY);
        Some(Some(self.working_directory.clone()))
    }
}

fn getcwd() -> String {
    std::env::current_dir().unwrap().display().to_string()
}

/// tests `ProcessFailedException` throws exception if the process was
/// successful.
#[test]
fn testProcessFailedExceptionThrowsException() {
    let mock = Arc::new(MockProcess {
        successful: true,
        ..MockProcess::default()
    });
    let process = Process::new(["php"]).with_overrides(mock.clone());

    let error = Error::process_failed(&process);

    assert_eq!(1, mock.calls(IS_SUCCESSFUL));
    assert!(error.instance_of("InvalidArgumentException"));
    assert_eq!(
        "Expected a failed process, but the given process was successful.",
        error.message()
    );
}

/// tests `ProcessFailedException` uses information from process output to
/// generate exception message.
#[test]
fn testProcessFailedExceptionPopulatesInformationFromProcessOutput() {
    let cmd = "php";
    let exit_code = 1;
    let exit_text = "General error";
    let output = "Command output";
    let error_output = "FATAL: Unexpected error";
    let working_directory = getcwd();

    let mock = Arc::new(MockProcess {
        working_directory: working_directory.clone(),
        ..MockProcess::default()
    });
    let process = Process::new([cmd]).with_overrides(mock.clone());

    let exception = Error::process_failed(&process);

    for method in [
        IS_SUCCESSFUL,
        GET_OUTPUT,
        GET_ERROR_OUTPUT,
        GET_EXIT_CODE,
        GET_EXIT_CODE_TEXT,
        IS_OUTPUT_DISABLED,
        GET_WORKING_DIRECTORY,
    ] {
        assert_eq!(1, mock.calls(method), "method {method}");
    }
    // assertStringMatchesFormat(): `%s` is the command line (on Windows,
    // `php` resolved through `PATH`).
    let message = exception.message().replace("'php'", "php");
    let (prefix, suffix) = (
        "The command \"",
        format!(
            "\" failed.\n\nExit Code: {exit_code}({exit_text})\n\nWorking directory: {working_directory}\n\nOutput:\n================\n{output}\n\nError Output:\n================\n{error_output}"
        ),
    );
    assert!(
        message.starts_with(prefix) && message.ends_with(&suffix),
        "{message}"
    );
    let command = &message[prefix.len()..message.len() - suffix.len()];
    assert!(!command.is_empty() && !command.contains('\n'), "{message}");
    if !cfg!(windows) {
        assert_eq!(cmd, command);
    }
}

/// Tests that `ProcessFailedException` does not extract information from
/// process output if it was previously disabled.
#[test]
fn testDisabledOutputInFailedExceptionDoesNotPopulateOutput() {
    let exit_code = 1;
    let exit_text = "General error";
    let working_directory = getcwd();

    let mock = Arc::new(MockProcess {
        output_disabled: true,
        working_directory: working_directory.clone(),
        ..MockProcess::default()
    });
    let process = Process::new(["php"]).with_overrides(mock.clone());

    let exception = Error::process_failed(&process);

    assert_eq!(1, mock.calls(IS_SUCCESSFUL));
    assert_eq!(0, mock.calls(GET_OUTPUT));
    assert_eq!(0, mock.calls(GET_ERROR_OUTPUT));
    assert_eq!(1, mock.calls(GET_EXIT_CODE));
    assert_eq!(1, mock.calls(GET_EXIT_CODE_TEXT));
    assert_eq!(1, mock.calls(IS_OUTPUT_DISABLED));
    assert_eq!(1, mock.calls(GET_WORKING_DIRECTORY));
    let message = exception.message();
    let expected_end = format!(
        "\" failed.\n\nExit Code: {exit_code}({exit_text})\n\nWorking directory: {working_directory}"
    );
    assert!(message.starts_with("The command \""), "{message}");
    assert!(message.ends_with(&expected_end), "{message}");
}
