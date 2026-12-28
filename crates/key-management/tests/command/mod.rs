//! The tests of the console commands.
//!
//! Upstream: none

mod command_pipe_test;
mod decrypt_command_test;
mod encrypt_command_test;
mod generate_data_key_command_test;
mod rewrap_data_keys_command_test;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_compatibility_tools::value::stream::fopen;
use symfony_console::command::command::Command;
use symfony_console::input::input::Input;
use symfony_console::input::input_stream::InputStream;
use symfony_console::output::output::BufferedOutput;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

/// What a command gave to a `CommandTester`.
pub struct Run {
    pub status: i64,
    /// `getDisplay()`: the standard output, with the errors unless they
    /// are captured apart.
    pub display: String,
    /// The bytes of `getDisplay()`.
    pub bytes: Vec<u8>,
    /// `getErrorOutput()`.
    pub errors: String,
}

impl Run {
    /// `preg_replace('/\s+/', ' ', $tester->getDisplay())`.
    pub fn folded(&self) -> String {
        self.display
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[track_caller]
    pub fn assert(&self, status: i64, message: &str) {
        assert_eq!(status, self.status, "{}", self.display);
        assert!(self.folded().contains(message), "{}", self.display);
    }

    /// The errors are apart from the standard output, which is empty.
    #[track_caller]
    pub fn assert_diagnostic(&self, status: i64, message: &str) {
        assert_eq!(status, self.status, "{}", self.errors);
        assert!(self.errors.contains(message), "{}", self.errors);
        assert_eq!("", self.display);
    }
}

/// `$tester->execute($input)`.
pub fn run(command: Command, input: PhpArray) -> Run {
    run_with(command, input, ExecuteOptions::default(), false)
}

/// `$tester->execute($input, ['capture_stderr_separately' => true])`.
fn run_apart(command: Command, input: PhpArray) -> Run {
    run_with(command, input, ExecuteOptions::default(), true)
}

fn run_with(command: Command, input: PhpArray, options: ExecuteOptions, apart: bool) -> Run {
    let mut tester = CommandTester::new(command);
    tester.set_capture_stderr_separately(apart);
    let status = tester.execute(input, options).unwrap();
    Run {
        status,
        display: tester.get_display(false).unwrap(),
        // The standard output that is apart is only text.
        bytes: tester
            .get_output()
            .map_or_else(Vec::new, |output| output.get_stream().clone()),
        errors: if apart {
            tester.get_error_output(false).unwrap()
        } else {
            String::new()
        },
    }
}

/// Runs a command with `stdin` as the stream of its input: the exit code
/// and the output.
fn run_with_stream(mut command: Command, input: PhpArray, stdin: &[u8]) -> (i64, Vec<u8>) {
    let stream = InputStream::from(fopen(b"php://memory", b"r+").unwrap().unwrap());
    stream.fwrite(stdin).unwrap();
    stream.rewind().unwrap();
    let mut input = Input::array(input, None).unwrap();
    input.set_stream(stream);
    let mut output = BufferedOutput::new(None, false, None);
    let status = command.run(&mut input, &mut output).unwrap();
    (status, output.fetch_bytes())
}
