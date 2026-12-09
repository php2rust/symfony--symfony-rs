//! The parts of symfony/process that the compressors call:
//! `ExecutableFinder::find()` (the `PATH` directories, then
//! `command -v`) and `(new Process($command))->mustRun()` (the command
//! run without a shell, its default timeout of 60 seconds, and
//! `ProcessFailedException`'s and `ProcessTimedOutException`'s
//! messages). symfony/process itself is not ported; this module keeps
//! only what `CompressorTrait` needs.
//!
//! Upstream: none

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use php_value::path::{from_os_string, to_path};

use crate::exception::{Class, Error};

/// `Process`'s default timeout, in seconds.
const TIMEOUT: u64 = 60;

/// `ExecutableFinder::find($name)` on Unix: the first `PATH` directory
/// (an empty entry is `.`) that holds an executable file of that name,
/// else what `command -v` answers for a plain name.
pub(crate) fn find_executable(name: &str) -> Option<Vec<u8>> {
    let dirs = std::env::var_os("PATH")
        .or_else(|| std::env::var_os("Path"))
        .unwrap_or_default();
    for dir in from_os_string(dirs).split(|&c| c == b':') {
        let dir = if dir.is_empty() { b".".as_slice() } else { dir };
        let file = [dir, b"/", name.as_bytes()].concat();
        if is_executable_file(&file) {
            return Some(file);
        }
    }
    if name.contains('/') {
        return None;
    }
    // exec('command -v -- '.escapeshellarg($name)): the first line
    let output = Command::new("/bin/sh")
        .arg("-c")
        .arg(format!(
            "command -v -- {}",
            escape_argument(name.as_bytes())
        ))
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let first = output.stdout.split(|&c| c == b'\n').next()?;
    (!first.is_empty() && is_executable(first)).then(|| first.to_vec())
}

fn is_executable_file(path: &[u8]) -> bool {
    to_path(path)
        .and_then(|p| std::fs::metadata(p).ok())
        .is_some_and(|m| m.is_file() && executable_mode(&m))
}

fn is_executable(path: &[u8]) -> bool {
    to_path(path)
        .and_then(|p| std::fs::metadata(p).ok())
        .is_some_and(|m| executable_mode(&m))
}

#[cfg(unix)]
fn executable_mode(metadata: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    metadata.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn executable_mode(_metadata: &std::fs::Metadata) -> bool {
    true
}

/// `Process::escapeArgument()` on Unix: `''` quoting.
fn escape_argument(argument: &[u8]) -> String {
    if argument.is_empty() {
        return "\"\"".to_owned();
    }
    let text = String::from_utf8_lossy(argument).replace('\'', "'\\''");
    format!("'{text}'")
}

/// `Process::getCommandLine()`: the escaped arguments joined by spaces.
fn command_line(command: &[Vec<u8>]) -> String {
    command
        .iter()
        .map(|argument| escape_argument(argument))
        .collect::<Vec<_>>()
        .join(" ")
}

/// `Process::$exitCodes`: the text of an exit code.
fn exit_code_text(code: i32) -> &'static str {
    match code {
        0 => "OK",
        1 => "General error",
        2 => "Misuse of shell builtins",
        126 => "Invoked command cannot execute",
        127 => "Command not found",
        128 => "Invalid exit argument",
        129 => "Hangup",
        130 => "Interrupt",
        131 => "Quit and dump core",
        132 => "Illegal instruction",
        133 => "Trace/breakpoint trap",
        134 => "Process aborted",
        135 => "Bus error: \"access to undefined portion of memory object\"",
        136 => "Floating point exception: \"erroneous arithmetic operation\"",
        137 => "Kill (terminate immediately)",
        138 => "User-defined 1",
        139 => "Segmentation violation",
        140 => "User-defined 2",
        141 => "Write to pipe with no one reading",
        142 => "Signal raised by alarm",
        143 => "Termination (request to terminate)",
        145 => "Child process terminated, stopped (or continued*)",
        146 => "Continue if stopped",
        147 => "Stop executing temporarily",
        148 => "Terminal stop signal",
        149 => "Background process attempting to read from tty (\"in\")",
        150 => "Background process attempting to write to tty (\"out\")",
        151 => "Urgent data available on socket",
        152 => "CPU time limit exceeded",
        153 => "File size limit exceeded",
        154 => "Signal raised by timer counting virtual time: \"virtual timer expired\"",
        155 => "Profiling timer expired",
        157 => "Pollable event",
        159 => "Bad syscall",
        _ => "Unknown error",
    }
}

/// The exit code PHP reports: the status, or 128 plus the signal.
fn exit_code(status: std::process::ExitStatus) -> i32 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return 128 + signal;
        }
    }
    status.code().unwrap_or(-1)
}

fn reader(pipe: Option<impl Read + Send + 'static>) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut buffer = Vec::new();
        if let Some(mut pipe) = pipe {
            // what the pipe gave before an error is the output
            let _ = pipe.read_to_end(&mut buffer);
        }
        buffer
    })
}

/// Waits up to the timeout; `None` when it passed (the child is killed).
fn wait(child: &mut Child) -> std::io::Result<Option<std::process::ExitStatus>> {
    let deadline = Instant::now() + Duration::from_secs(TIMEOUT);
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        if Instant::now() >= deadline {
            child.kill()?;
            child.wait()?;
            return Ok(None);
        }
        thread::sleep(Duration::from_millis(5));
    }
}

/// `(new Process($command))->mustRun()`: a `ProcessFailedException` or
/// a `ProcessTimedOutException`.
pub(crate) fn must_run(command: &[Vec<u8>]) -> Result<(), Error> {
    let line = command_line(command);
    let working_directory = std::env::current_dir().map_or_default(|dir| {
        String::from_utf8_lossy(&from_os_string(dir.into_os_string())).into_owned()
    });
    let failed = |code: i32, output: &[u8], error_output: &[u8]| {
        let message = format!(
            "The command \"{line}\" failed.\n\nExit Code: {code}({})\n\nWorking directory: \
             {working_directory}\n\nOutput:\n================\n{}\n\nError \
             Output:\n================\n{}",
            exit_code_text(code),
            String::from_utf8_lossy(output),
            String::from_utf8_lossy(error_output),
        );
        Error::new(Class::ProcessFailed, message)
    };

    let Some((program, arguments)) = command.split_first() else {
        return Err(failed(127, b"", b""));
    };
    let (Some(program), Some(arguments)) = (
        to_path(program),
        arguments
            .iter()
            .map(|a| to_path(a))
            .collect::<Option<Vec<_>>>(),
    ) else {
        return Err(failed(127, b"", b""));
    };
    // proc_open() with an argument list: the child exits with 127 when
    // the program cannot be executed
    let Ok(mut child) = Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    else {
        return Err(failed(127, b"", b""));
    };
    let stdout = reader(child.stdout.take());
    let stderr = reader(child.stderr.take());
    let status = wait(&mut child).map_err(|e| failed(-1, b"", e.to_string().as_bytes()))?;
    let output = stdout.join().unwrap_or_default();
    let error_output = stderr.join().unwrap_or_default();
    match status {
        None => Err(Error::new(
            Class::ProcessTimedOut,
            format!("The process \"{line}\" exceeded the timeout of {TIMEOUT} seconds."),
        )),
        Some(status) if status.success() => Ok(()),
        Some(status) => Err(failed(exit_code(status), &output, &error_output)),
    }
}
