//! Upstream: symfony/tui Tests/Terminal/TerminalTest.php
//!
//! Upstream's fixtures (`Tests/Fixtures/*.php`) are PHP scripts run as
//! child processes. Here the child is this test binary, which runs the
//! ignored `fixture` test with the fixture's name in an environment
//! variable; the harness's "running 1 test" line it prints first is read
//! away before the test reads the child's output.

use std::cell::{Cell, RefCell};
use std::ffi::OsStr;
use std::io::{self, PipeReader, Read, Write};
use std::os::fd::AsFd;
use std::process::{Child, ChildStderr, ChildStdin, Command, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use php2rs_rustfony_tui::terminal::{Callback, InputCallback, Terminal, TerminalInterface, env};
use revolt_event_loop::{CallbackType, EventLoop};
use rstest::rstest;
use rustix::event::{PollFd, PollFlags, Timespec};

use crate::support::assert_contains;

/// The environment variable that names the fixture the child runs.
const FIXTURE: &str = "SYMFONY_TUI_TERMINAL_FIXTURE";
/// The fixture's argument, PHP's `$argv[1]`.
const FIXTURE_ARGUMENT: &str = "SYMFONY_TUI_TERMINAL_FIXTURE_ARGUMENT";
/// What the test harness prints before it runs the fixture.
const HARNESS_PREAMBLE: &[u8] = b"running 1 test\n";

/// `setUp()`.
fn set_up() {
    for name in ["COLUMNS", "LINES"] {
        env::putenv(name, None);
    }
}

#[test]
fn testFireAndForgetDoesNotBlock() {
    set_up();
    let terminal = Terminal::new();

    let start = Instant::now();
    terminal.fire_and_forget(&["sleep", "10"]);
    let elapsed = start.elapsed().as_secs_f64();

    // Should return nearly instantly, not wait 10 seconds
    assert!(elapsed < 1.0, "{elapsed}");
}

#[test]
fn testFireAndForgetProcessSurvivesCallerScope() {
    set_up();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let marker = std::env::temp_dir().join(format!("faf_{}_{nanos}", std::process::id()));

    let terminal = Terminal::new();

    // Start a background command that creates a marker file after a short delay
    let command = format!(
        "sleep 1 && touch {}",
        escapeshellarg(marker.to_str().unwrap())
    );
    terminal.fire_and_forget(&["sh", "-c", &command]);

    // The process must still be running after fireAndForget returns
    assert!(!marker.exists());

    // Wait for the background process to finish
    let deadline = Instant::now() + Duration::from_secs(5);
    while !marker.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(100));
    }

    assert!(marker.exists());
    let _ = std::fs::remove_file(&marker);
}

/// A pseudo-terminal whose window size was never set makes "stty size"
/// report "0 0". A zero size means the size is unknown, not that the
/// terminal is zero cells wide.
#[test]
fn testZeroDimensionsFallBackToTheDefaultSize() {
    set_up();
    let terminal = Terminal::new();

    terminal.set_cached_columns(Some(0));
    terminal.set_cached_rows(Some(0));

    assert_eq!(80, terminal.get_columns());
    assert_eq!(24, terminal.get_rows());

    // Only zero is special-cased: a reported size is returned as is
    terminal.set_cached_columns(Some(120));
    terminal.set_cached_rows(Some(40));

    assert_eq!(120, terminal.get_columns());
    assert_eq!(40, terminal.get_rows());
}

#[test]
fn testUsesTheSizeFromTheEnvironmentWhenSttyCannotTell() {
    set_up();
    let terminal = Terminal::new();
    terminal.set_cached_columns(Some(0));
    terminal.set_cached_rows(Some(0));

    env::putenv("COLUMNS", Some("132"));
    env::putenv("LINES", Some("40"));

    assert_eq!(132, terminal.get_columns());
    assert_eq!(40, terminal.get_rows());

    for invalid in ["0", "-1", "wide", ""] {
        env::putenv("COLUMNS", Some(invalid));
        assert_eq!(80, terminal.get_columns(), "{invalid}");
    }
}

#[test]
fn testStartForgetsTheSizeReadBefore() {
    set_up();
    let mut process = Fixture::spawn(
        "size_after_start",
        None,
        &[("COLUMNS", "50"), ("LINES", "30")],
        true,
    );
    drop(process.stdin.take());
    let output = process.read_to_end();

    assert_eq!(Some(0), process.close(), "{}", show(&output));
    assert_contains(b"[before 80x24]", &output);
    assert_contains(b"[after 50x30]", &output);
}

#[test]
fn testAnEscapeSequenceThatNeverCompletesStopsHoldingInputBack() {
    set_up();
    let (terminal, received) = start_input_processing();

    // A legacy terminal sends Alt+] as ESC ], which opens an OSC sequence
    terminal.process_input(b"\x1b]");
    terminal.process_input(b"abc\x03");

    assert_eq!(Vec::<Vec<u8>>::new(), *received.borrow());

    EventLoop::run().unwrap();

    assert_eq!(
        vec![
            b"\x1b]".to_vec(),
            b"a".to_vec(),
            b"b".to_vec(),
            b"c".to_vec(),
            b"\x03".to_vec()
        ],
        *received.borrow()
    );
}

#[test]
fn testTheStartOfASplitSequenceIsDroppedWhenItsEndNeverComes() {
    set_up();
    let (terminal, received) = start_input_processing();

    terminal.process_input(b"\x1b[1;5");

    EventLoop::run().unwrap();

    terminal.process_input(b"2a");

    assert_eq!(vec![b"2".to_vec(), b"a".to_vec()], *received.borrow());
}

#[test]
fn testLeavesNoCallbackBehindWhenAPendingKeyStopsTheTerminal() {
    set_up();
    let mut process = Fixture::spawn("stop_on_escape", None, &[], false);

    process.read_until(b"\x1b[?u");
    process.write(b"\x1b");
    process.read_until(b"\x1b[?2004l");
    let output = process.read_to_end();
    drop(process.stdin.take());
    let errors = process.read_errors();

    assert_eq!(Some(0), process.close(), "{errors}");
    assert_eq!(show(b"[no callback left]"), show(&output));
}

#[test]
fn testAnEscapeSequenceSplitAcrossReadsIsNotTakenForTheEscapeKey() {
    set_up();
    let (terminal, received) = start_input_processing();

    terminal.process_input(b"\x1b");
    terminal.process_input(b"[A");

    assert_eq!(vec![b"\x1b[A".to_vec()], *received.borrow());
}

#[test]
fn testALoneEscapeIsTheEscapeKeyOnceNothingFollows() {
    set_up();
    let (terminal, received) = start_input_processing();

    terminal.process_input(b"\x1b");

    assert_eq!(Vec::<Vec<u8>>::new(), *received.borrow());

    EventLoop::run().unwrap();

    assert_eq!(vec![b"\x1b".to_vec()], *received.borrow());
}

#[test]
fn testALoneEscapeWaitsLongerOverSsh() {
    set_up();
    let terminal = Terminal::new();

    // putenv() writes this thread's overlay, so nothing is left to restore
    // for the other tests (upstream's finally block).
    env::putenv("SSH_CONNECTION", None);
    env::putenv("SSH_TTY", None);
    assert_eq!(0.01_f64.to_bits(), terminal.get_escape_timeout().to_bits());

    env::putenv("SSH_CONNECTION", Some("192.0.2.1 50000 192.0.2.2 22"));
    assert_eq!(0.1_f64.to_bits(), terminal.get_escape_timeout().to_bits());

    env::putenv("SSH_CONNECTION", None);
    env::putenv("SSH_TTY", Some("/dev/ttys001"));
    assert_eq!(0.1_f64.to_bits(), terminal.get_escape_timeout().to_bits());
}

#[test]
fn testWritesTheWholeStringWhenStdoutIsNonBlocking() {
    set_up();
    // More than a pipe buffer holds, so the child has to wait for the reader
    let length = 1_000_000;

    let mut process = Fixture::spawn(
        "write_to_non_blocking_stdout",
        Some(&length.to_string()),
        &[],
        false,
    );
    drop(process.stdin.take());
    let output = process.read_to_end();
    let errors = process.read_errors();

    assert_eq!(Some(0), process.close(), "{errors}");
    assert_eq!(length + 5, output.len());
    assert!(output.ends_with(b"[end]"));
}

#[test]
fn testStopsWatchingStdinOnceItReachedEof() {
    set_up();
    let mut process = Fixture::spawn("stdin_at_eof", None, &[], false);
    drop(process.stdin.take());
    let output = process.read_to_end();
    let errors = process.read_errors();

    assert_eq!(Some(0), process.close(), "{errors}");
    assert!(
        output.ends_with(b"[stdin no longer watched]"),
        "{}",
        show(&output)
    );
}

#[test]
fn testLeavesNoCallbackBehindOnceStoppedAfterStdinReachedEof() {
    set_up();
    let mut process = Fixture::spawn("stop_after_stdin_eof", None, &[], false);
    drop(process.stdin.take());
    let output = process.read_to_end();
    let errors = process.read_errors();

    assert_eq!(Some(0), process.close(), "{errors}");
    assert_contains(b"[kept alive]", &output);
    assert!(output.ends_with(b"[no callback left]"), "{}", show(&output));
}

#[test]
fn testWriteGivesUpWhenNothingReadsStdoutAnymore() {
    set_up();
    let mut process = Fixture::spawn("write_to_non_blocking_stdout", Some("1000000"), &[], false);
    drop(process.stdin.take());
    drop(process.stdout.take());

    let deadline = Instant::now() + Duration::from_secs(10);
    let mut status = process.child.try_wait().unwrap();
    while status.is_none() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
        status = process.child.try_wait().unwrap();
    }
    if status.is_none() {
        let _ = process.child.kill();
    }
    let errors = process.read_errors();
    process.close();

    let status = status.expect("The write keeps retrying after the reader went away.");
    assert_eq!(Some(0), status.code(), "{errors}");
}

#[test]
fn testDiscardsTheKeyReleasesStillOnTheirWayWhenStopping() {
    set_up();
    let mut process = Fixture::spawn("stop_on_ctrl_c", None, &[], false);

    process.read_until(b"\x1b[?u");
    process.write(b"\x1b[?0u");
    process.read_until(b"\x1b[>7u");
    process.write(b"\x1b[99;5u");

    // The key was released before the terminal got the sequence that disables the protocol
    process.read_until(b"\x1b[<u\x1b[?u");
    process.write(b"\x1b[99;5:3u");
    std::thread::sleep(Duration::from_millis(50));
    // The reply can be split across reads
    process.write(b"\x1b[?");
    std::thread::sleep(Duration::from_millis(50));
    process.write(b"0ufor the shell");
    drop(process.stdin.take());

    process.read_until(b"[stopped]");
    let output = process.read_to_end();
    let errors = process.read_errors();

    assert_eq!(Some(0), process.close(), "{errors}");
    assert_eq!(show(b"for the shell"), show(&output));
}

#[rstest]
#[case::closed(true)]
#[case::silent(false)]
fn testStopsWithoutAReplyOfTheTerminal(#[case] closed: bool) {
    set_up();
    let mut process = Fixture::spawn("stop_on_ctrl_c", None, &[], false);

    process.read_until(b"\x1b[?u");
    process.write(b"\x1b[?0u");
    process.read_until(b"\x1b[>7u");
    process.write(b"\x1b[99;5u");
    process.read_until(b"\x1b[<u\x1b[?u");

    if closed {
        drop(process.stdin.take());
        process.read_until(b"[stopped]");
    } else {
        process.read_until(b"[stopped]");
        drop(process.stdin.take());
    }

    drop(process.stdout.take());
    let errors = process.read_errors();

    assert_eq!(Some(0), process.close(), "{errors}");
}

/// What a terminal forwarded to its input handler.
type Received = Rc<RefCell<Vec<Vec<u8>>>>;

/// `startInputProcessing()`: a terminal that processes the input it is
/// given, with what it forwards.
fn start_input_processing() -> (Terminal, Received) {
    let terminal = Terminal::new();
    let received = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&received);
    terminal.start_input_processing(Box::new(move |data: &[u8]| {
        sink.borrow_mut().push(data.to_vec());
    }));

    (terminal, received)
}

/// Bytes as text, with ESC as `\033` (`addcslashes($s, "\x1b")`).
fn show(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace('\x1b', "\\033")
}

/// `escapeshellarg()`.
fn escapeshellarg(argument: &str) -> String {
    format!("'{}'", argument.replace('\'', "'\\''"))
}

/// A fixture running as a child process, PHP's `proc_open()` with pipes.
pub(crate) struct Fixture {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: Option<PipeReader>,
    stderr: Option<ChildStderr>,
}

impl Fixture {
    /// Starts the fixture `name`, with standard error in the output when
    /// `merge_stderr` (`2 => ['redirect', 1]`), and reads away what the
    /// test harness prints before it.
    pub(crate) fn spawn(
        name: &str,
        argument: Option<&str>,
        envs: &[(&str, &str)],
        merge_stderr: bool,
    ) -> Self {
        let (reader, writer) = io::pipe().unwrap();
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args([
                "terminal_test::fixture",
                "--ignored",
                "--nocapture",
                "--test-threads=1",
                "-q",
            ])
            .env(FIXTURE, name)
            .envs(
                envs.iter()
                    .map(|&(name, value)| (OsStr::new(name), OsStr::new(value))),
            )
            .stdin(Stdio::piped());
        if let Some(argument) = argument {
            command.env(FIXTURE_ARGUMENT, argument);
        }
        if merge_stderr {
            command.stderr(writer.try_clone().unwrap());
        } else {
            command.stderr(Stdio::piped());
        }
        command.stdout(writer);
        let mut child = command.spawn().unwrap();
        // The pipe's write end now belongs to the child only.
        drop(command);

        let mut fixture = Self {
            stdin: child.stdin.take(),
            stdout: Some(reader),
            stderr: child.stderr.take(),
            child,
        };
        fixture.read_until(HARNESS_PREAMBLE);

        fixture
    }

    /// `fwrite($pipes[0], $data)`.
    fn write(&mut self, data: &[u8]) {
        let stdin = self.stdin.as_mut().unwrap();
        stdin.write_all(data).unwrap();
        stdin.flush().unwrap();
    }

    /// `readUntil()`: reads the output byte by byte until it ends with `end`.
    pub(crate) fn read_until(&mut self, end: &[u8]) {
        let stdout = self.stdout.as_mut().unwrap();
        let mut output = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(10);

        while !output.ends_with(end) {
            let timeout = Timespec {
                tv_sec: 10,
                tv_nsec: 0,
            };
            let ready = {
                let fd = stdout.as_fd();
                let mut fds = [PollFd::new(&fd, PollFlags::IN)];
                rustix::event::poll(&mut fds, Some(&timeout)).unwrap_or(0)
            };
            let mut byte = [0; 1];
            assert!(
                Instant::now() <= deadline
                    && ready != 0
                    && stdout.read(&mut byte).unwrap_or(0) != 0,
                "Expected \"{}\", got \"{}\".",
                show(end),
                show(&output)
            );
            output.push(byte[0]);
        }
    }

    /// `stream_get_contents($pipes[1])`.
    fn read_to_end(&mut self) -> Vec<u8> {
        let mut output = Vec::new();
        self.stdout
            .take()
            .unwrap()
            .read_to_end(&mut output)
            .unwrap();
        output
    }

    /// `stream_get_contents($pipes[2])`.
    pub(crate) fn read_errors(&mut self) -> String {
        let mut errors = Vec::new();
        if let Some(mut stderr) = self.stderr.take() {
            stderr.read_to_end(&mut errors).unwrap();
        }
        String::from_utf8_lossy(&errors).into_owned()
    }

    /// `fclose($pipes[0])`.
    pub(crate) fn close_stdin(&mut self) {
        drop(self.stdin.take());
    }

    /// `proc_get_status($process)`: `running`, or the exit code and
    /// signal (`exitcode`, `termsig`) once the child ended.
    pub(crate) fn status(&mut self) -> (bool, i32, i32) {
        use std::os::unix::process::ExitStatusExt;

        match self.child.try_wait().unwrap() {
            None => (true, -1, 0),
            Some(status) => (
                false,
                status.code().unwrap_or(-1),
                status.signal().unwrap_or(0),
            ),
        }
    }

    /// `proc_terminate($process)`: SIGTERM.
    pub(crate) fn terminate(&mut self) {
        let pid = rustix::process::Pid::from_raw(i32::try_from(self.child.id()).unwrap()).unwrap();
        let _ = rustix::process::kill_process(pid, rustix::process::Signal::TERM);
    }

    /// `proc_close()`: the exit code.
    pub(crate) fn close(mut self) -> Option<i32> {
        drop(self.stdin.take());
        drop(self.stdout.take());
        self.child.wait().unwrap().code()
    }
}

/// The fixtures (upstream's `Tests/Fixtures/*.php`), run in the child
/// process the tests above start.
#[test]
#[ignore = "the child process of the tests above, as upstream's Tests/Fixtures scripts"]
fn fixture() {
    let Ok(name) = std::env::var(FIXTURE) else {
        return;
    };

    match name.as_str() {
        "size_after_start" => size_after_start(),
        "stdin_at_eof" => stdin_at_eof(),
        "stop_after_stdin_eof" => stop_after_stdin_eof(),
        "stop_on_ctrl_c" => stop_on_ctrl_c(),
        "stop_on_escape" => stop_on_escape(),
        "write_to_non_blocking_stdout" => write_to_non_blocking_stdout(),
        "run_with_stdin_at_eof" => run_with_stdin_at_eof(),
        _ => panic!("No fixture {name}."),
    }

    // As the PHP script ends: the harness prints nothing after it.
    let _ = io::stdout().flush();
    std::process::exit(0);
}

/// `echo $text`.
fn echo(text: &[u8]) {
    let mut stdout = io::stdout();
    let _ = stdout.write_all(text);
    let _ = stdout.flush();
}

/// `static function (): void {}` as an input handler.
fn no_input() -> InputCallback {
    Box::new(|_: &[u8]| {})
}

/// `static function (): void {}`.
fn nothing() -> Callback {
    Box::new(|| {})
}

/// `Tests/Fixtures/size_after_start.php`
fn size_after_start() {
    let mut terminal = Terminal::new();
    terminal.set_cached_columns(Some(80));
    terminal.set_cached_rows(Some(24));
    echo(
        format!(
            "[before {}x{}]",
            terminal.get_columns(),
            terminal.get_rows()
        )
        .as_bytes(),
    );

    terminal.start(no_input(), nothing(), nothing());
    echo(format!("[after {}x{}]", terminal.get_columns(), terminal.get_rows()).as_bytes());
    terminal.stop();
}

/// Gives the loop a few turns, so that STDIN has been polled at least once
/// whatever the driver, then calls `report`.
fn after_turns(turns: Rc<Cell<i32>>, report: Rc<dyn Fn()>) {
    EventLoop::defer(move |_| {
        turns.set(turns.get() - 1);
        if turns.get() > 0 {
            after_turns(Rc::clone(&turns), Rc::clone(&report));

            return Ok(());
        }

        report();
        Ok(())
    });
}

/// `Tests/Fixtures/stdin_at_eof.php`
fn stdin_at_eof() {
    let mut terminal = Terminal::new();
    terminal.start(no_input(), nothing(), nothing());

    after_turns(
        Rc::new(Cell::new(5)),
        Rc::new(|| {
            let watched = EventLoop::get_identifiers().iter().any(|id| {
                EventLoop::get_type(id).is_ok_and(|kind| kind == CallbackType::Readable)
                    && EventLoop::is_enabled(id).unwrap_or(false)
            });

            echo(if watched {
                b"[stdin still watched]"
            } else {
                b"[stdin no longer watched]"
            });
            std::process::exit(0);
        }),
    );

    EventLoop::run().unwrap();
}

/// `Tests/Fixtures/stop_after_stdin_eof.php`
fn stop_after_stdin_eof() {
    let terminal = Rc::new(RefCell::new(Terminal::new()));
    terminal
        .borrow_mut()
        .start(no_input(), nothing(), nothing());

    let stopped = Rc::clone(&terminal);
    after_turns(
        Rc::new(Cell::new(5)),
        Rc::new(move || {
            echo(if EventLoop::get_identifiers().is_empty() {
                b"[nothing kept alive]"
            } else {
                b"[kept alive]"
            });

            stopped.borrow_mut().stop();

            echo(if EventLoop::get_identifiers().is_empty() {
                b"[no callback left]"
            } else {
                b"[callbacks left]"
            });
            std::process::exit(0);
        }),
    );

    EventLoop::run().unwrap();
}

/// `Tests/Fixtures/stop_on_ctrl_c.php`
fn stop_on_ctrl_c() {
    let terminal = Rc::new(RefCell::new(Terminal::new()));
    let stopped = Rc::clone(&terminal);
    terminal.borrow_mut().start(
        Box::new(move |data: &[u8]| {
            if data == b"\x1b[99;5u" {
                stopped.borrow_mut().stop();
            }
        }),
        nothing(),
        nothing(),
    );

    EventLoop::run().unwrap();

    echo(b"[stopped]");

    // What a shell would read next, as it reads the file descriptor and not what PHP buffered
    let mut rest = Vec::new();
    let mut data = [0; 4096];
    while let Ok(length @ 1..) = rustix::io::read(io::stdin(), &mut data) {
        rest.extend_from_slice(&data[..length]);
    }
    echo(&rest);
}

/// `Tests/Fixtures/stop_on_escape.php`
fn stop_on_escape() {
    let terminal = Rc::new(RefCell::new(Terminal::new()));
    let stopped = Rc::clone(&terminal);
    terminal.borrow_mut().start(
        Box::new(move |data: &[u8]| {
            if data != b"\x1b" {
                return;
            }

            stopped.borrow_mut().stop();

            // Runs once the timer that emitted the Escape key returned
            EventLoop::defer(|_| {
                echo(if EventLoop::get_identifiers().is_empty() {
                    b"[no callback left]"
                } else {
                    b"[callbacks left]"
                });
                Ok(())
            });
        }),
        nothing(),
        nothing(),
    );

    EventLoop::run().unwrap();
}

/// `Tests/Fixtures/write_to_non_blocking_stdout.php`
fn write_to_non_blocking_stdout() {
    let length: usize = std::env::var(FIXTURE_ARGUMENT).unwrap().parse().unwrap();

    // The uv event loop driver makes STDOUT non-blocking, as it shares its file description with STDIN
    rustix::io::ioctl_fionbio(io::stdout(), true).unwrap();

    let mut text = vec![b'x'; length];
    text.extend_from_slice(b"[end]");
    Terminal::new().write(&text);
}

/// `Tests/Fixtures/run_with_stdin_at_eof.php`: a TUI whose STDIN is at
/// end of file.
fn run_with_stdin_at_eof() {
    let tui = php2rs_rustfony_tui::Tui::on_terminal(php2rs_rustfony_tui::TuiOptions::default());
    let text: php2rs_rustfony_tui::widget::WidgetRef =
        php2rs_rustfony_tui::widget::TextWidget::new("Hello");
    tui.add(text);

    echo(b"[run]\n");

    tui.run().unwrap();

    echo(b"[run returned]");
}
