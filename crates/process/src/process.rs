//! Port of Symfony\Component\Process\Process.php: runs a command in a
//! child process, with its input, outputs, timeouts and signals.
//!
//! A `Process` is a shared handle (`Arc`), as PHP shares the object: a
//! callback can hold a clone and call `stop()` or `signal()` on the
//! process that calls it. PHP's `clone` (which `restart()` uses) is
//! [`Process::clone_process()`]. Callbacks run without the process's
//! lock, so they can call any of its methods.
//!
//! The methods that only read the status (`isRunning()`, `getExitCode()`,
//! `getStatus()`...) read the pipes too, and pass the output to the
//! callback, as in PHP. An error a callback returns there is kept and
//! returned by the next method that returns a `Result`.
//!
//! On Windows, as upstream: commands run through `cmd.exe /V:ON /E:ON /D
//! /C` with upstream's escaping (`prepareWindowsCommandLine()`), signals
//! are `taskkill /F /T`, environment names compare without case, and
//! TTY and PTY modes are refused.
//!
//! Differences (README.md): no `--enable-sigchild` fallback; on Unix,
//! signals go through `kill()` and ignored signals are set to "ignore" in
//! the child (a `trap` before the command) where PHP blocks them with
//! `pcntl_sigprocmask()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/process Process.php

use std::collections::BTreeSet;
use std::fmt;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::env;
use crate::exception::{Error, Result, TYPE_GENERAL, TYPE_IDLE};
use crate::pipes::Pipes;
use crate::process_utils::{Input, validate_input};

/// `Process::ERR`.
pub const ERR: &str = "err";
/// `Process::OUT`.
pub const OUT: &str = "out";

/// `Process::STDIN`.
pub const STDIN: i64 = 0;
/// `Process::STDOUT`.
pub const STDOUT: i64 = 1;
/// `Process::STDERR`.
pub const STDERR: i64 = 2;

/// `Process::TIMEOUT_PRECISION`, in seconds.
pub const TIMEOUT_PRECISION: f64 = 0.2;

/// `Process::ITER_NON_BLOCKING`: iterating over outputs does not block.
pub const ITER_NON_BLOCKING: i64 = 1;
/// `Process::ITER_KEEP_OUTPUT`: outputs are kept while iterating.
pub const ITER_KEEP_OUTPUT: i64 = 2;
/// `Process::ITER_SKIP_OUT`: STDOUT is skipped while iterating.
pub const ITER_SKIP_OUT: i64 = 4;
/// `Process::ITER_SKIP_ERR`: STDERR is skipped while iterating.
pub const ITER_SKIP_ERR: i64 = 8;

/// `Process::WINDOWS_ENV_BLOCK_MAX_LENGTH`.
const WINDOWS_ENV_BLOCK_MAX_LENGTH: usize = 32767;

/// `Process::class`.
pub const CLASS: &str = "Symfony\\Component\\Process\\Process";

/// A process status: `Process::STATUS_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ready,
    Started,
    Terminated,
}

impl Status {
    /// `Process::STATUS_READY`, `STATUS_STARTED`, `STATUS_TERMINATED`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Started => "started",
            Self::Terminated => "terminated",
        }
    }
}

/// `Process::$exitCodes`: the text of an exit code.
pub fn exit_code_text(code: i64) -> Option<&'static str> {
    Some(match code {
        0 => "OK",
        1 => "General error",
        2 => "Misuse of shell builtins",
        126 => "Invoked command cannot execute",
        127 => "Command not found",
        128 => "Invalid exit argument",
        // signals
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
        // 144 - not defined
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
        // 156 - not defined
        157 => "Pollable event",
        // 158 - not defined
        159 => "Bad syscall",
        _ => return None,
    })
}

/// A callback: the output type ([`OUT`] or [`ERR`]) and the data. Its
/// result is what `waitUntil()` reads (`true` stops the wait).
pub type Callback = Box<dyn FnMut(&str, &[u8]) -> Result<bool> + Send>;

/// The methods a PHP subclass (or a test double) of `Process` overrides,
/// for the exceptions that read a process. `None` keeps `Process`'s own
/// answer.
#[expect(
    clippy::option_option,
    reason = "`None` keeps Process's answer; `Some(None)` is PHP's null"
)]
pub trait ProcessOverrides: Send + Sync {
    fn is_successful(&self) -> Option<bool> {
        None
    }
    fn get_output(&self) -> Option<String> {
        None
    }
    fn get_error_output(&self) -> Option<String> {
        None
    }
    fn get_exit_code(&self) -> Option<Option<i64>> {
        None
    }
    fn get_exit_code_text(&self) -> Option<Option<String>> {
        None
    }
    fn is_output_disabled(&self) -> Option<bool> {
        None
    }
    fn get_working_directory(&self) -> Option<Option<String>> {
        None
    }
}

/// The command: an argument list, or a shell command line.
#[derive(Debug, Clone)]
enum Commandline {
    Array(Vec<String>),
    Shell(String),
}

/// `proc_get_status()`'s answer.
#[expect(clippy::struct_excessive_bools, reason = "proc_get_status()'s keys")]
#[derive(Debug, Clone, Copy, Default)]
struct ProcessInformation {
    running: bool,
    pid: u32,
    exitcode: i64,
    signaled: bool,
    termsig: i64,
    stopped: bool,
    stopsig: i64,
}

/// `php://temp`: the output buffer, with PHP's stream position and end
/// flag.
#[derive(Debug, Default)]
struct TempBuffer {
    data: Vec<u8>,
    position: usize,
    eof: bool,
}

impl TempBuffer {
    /// `fseek(SEEK_END)`, `fwrite()`, `fseek($offset)`.
    fn append(&mut self, data: &[u8], offset: usize) {
        self.data.extend_from_slice(data);
        self.position = offset;
        self.eof = false;
    }

    /// `stream_get_contents($stream, -1, $offset)`.
    fn contents_from(&mut self, offset: usize) -> Vec<u8> {
        let start = offset.min(self.data.len());
        self.position = self.data.len();
        self.eof = true;
        self.data[start..].to_vec()
    }

    /// `ftruncate($stream, 0)` and `fseek($stream, 0)`.
    fn clear(&mut self) {
        self.data.clear();
        self.position = 0;
        self.eof = false;
    }
}

/// The options `setOptions()` accepts.
#[derive(Debug, Clone, Default)]
struct Options {
    create_process_group: Option<Value>,
    create_new_console: Option<Value>,
    blocking_pipes: Option<Value>,
}

#[expect(clippy::struct_excessive_bools, reason = "Process's own properties")]
struct State {
    commandline: Commandline,
    cwd: Option<String>,
    env: PhpArray,
    input: Option<Input>,
    starttime: Option<f64>,
    last_output_time: Option<f64>,
    timeout: Option<f64>,
    idle_timeout: Option<f64>,
    exitcode: Option<i64>,
    information: Option<ProcessInformation>,
    output_disabled: bool,
    stdout: TempBuffer,
    stderr: TempBuffer,
    child: Option<Child>,
    status: Status,
    incremental_output_offset: usize,
    incremental_error_output_offset: usize,
    tty: bool,
    pty: bool,
    stdio_inherited: bool,
    options: Options,
    ignored_signals: Vec<i64>,
    pipes: Option<Pipes>,
    sent_signals: BTreeSet<i64>,
    /// What `start()` read: the type, the data, and whether `start()`'s
    /// callback got it.
    start_output: Vec<(&'static str, Vec<u8>, bool)>,
    /// Whether `start()` is reading, with a callback (`Some(true)`) or not.
    start_reading: Option<bool>,
    /// `$this->callback !== null`: from `start()` to `close()`.
    callback_active: bool,
    /// The callable given to `start()` or `wait()` (`buildCallback()`
    /// adds the output to the buffers itself).
    callback: Option<Callback>,
    /// Changes each time the callback is set or removed, so a callback
    /// taken out to run is put back only if nothing replaced it.
    callback_epoch: u64,
    /// An error a callback returned while a status method read the pipes.
    pending_error: Option<Error>,
    overrides: Option<Arc<dyn ProcessOverrides>>,
}

impl Drop for State {
    /// `__destruct()`: `stop(0)`. The pipes are closed after it, when they
    /// are dropped: on Windows this lets another process use the output
    /// files, which a process that still starts would open.
    fn drop(&mut self) {
        if self
            .options
            .create_new_console
            .as_ref()
            .is_some_and(Value::is_truthy)
        {
            return;
        }
        if let Some(child) = &mut self.child
            && matches!(child.try_wait(), Ok(None))
        {
            let _ = send_signal(child.id(), 15);
            std::thread::sleep(Duration::from_millis(1));
            if matches!(child.try_wait(), Ok(None)) {
                let _ = send_signal(child.id(), 9);
            }
            let _ = child.wait();
        }
    }
}

/// `Symfony\Component\Process\Process`.
#[derive(Clone)]
pub struct Process(Arc<Mutex<State>>);

impl fmt::Debug for Process {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = self.lock();
        f.debug_struct("Process")
            .field("commandline", &state.commandline)
            .field("cwd", &state.cwd)
            .field("status", &state.status)
            .finish_non_exhaustive()
    }
}

/// `microtime(true)`.
fn microtime() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

/// `getcwd()`.
fn getcwd() -> Option<String> {
    std::env::current_dir().ok().map(|p| {
        String::from_utf8_lossy(&php2rs_compatibility_tools::value::path::from_path(&p))
            .into_owned()
    })
}

/// `'\\' === \DIRECTORY_SEPARATOR`.
const WINDOWS: bool = cfg!(windows);

/// `exec(sprintf('taskkill /F /T /PID %d 2>&1', $pid), $output,
/// $exitCode)`: whether it succeeded, and its output lines.
fn taskkill(pid: u32) -> (bool, Vec<String>) {
    let output = Command::new("taskkill")
        .args(["/F", "/T", "/PID", &pid.to_string()])
        .stdin(std::process::Stdio::null())
        .output();
    match output {
        Ok(output) => {
            let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
            text.push_str(&String::from_utf8_lossy(&output.stderr));
            let lines = text.lines().map(|l| l.trim_end().to_owned()).collect();
            (output.status.success(), lines)
        }
        Err(error) => (false, vec![error.to_string()]),
    }
}

/// `taskkill` on Windows, where there are no signals.
#[cfg(not(unix))]
fn send_signal(pid: u32, _signal: i64) -> bool {
    taskkill(pid).0
}

/// `kill($pid, $signal)`, as `proc_terminate()` sends it.
#[cfg(unix)]
fn send_signal(pid: u32, signal: i64) -> bool {
    let Ok(raw) = i32::try_from(pid) else {
        return false;
    };
    let Ok(signal) = i32::try_from(signal) else {
        return false;
    };
    let (Some(pid), Some(signal)) = (
        rustix::process::Pid::from_raw(raw),
        rustix::process::Signal::from_named_raw(signal),
    ) else {
        return false;
    };
    rustix::process::kill_process(pid, signal).is_ok()
}

/// Waits until the child set the ignored signals to "ignore" (the `trap`
/// that runs before the command), so a signal sent right after `start()`
/// is ignored, as PHP blocks it before the child starts. Reads the
/// child's `SigIgn` mask in `/proc` (Linux); elsewhere it does not wait.
fn wait_for_ignored_signals(child: &mut Child, signals: &[i64]) {
    let mask: u64 = signals
        .iter()
        .filter(|s| (1..=64).contains(*s))
        .fold(0, |mask, s| mask | (1 << (s - 1)));
    let status = format!("/proc/{}/status", child.id());
    let deadline = std::time::Instant::now() + Duration::from_secs(1);
    while std::time::Instant::now() < deadline {
        let Ok(text) = std::fs::read_to_string(&status) else {
            return;
        };
        let ignored = text
            .lines()
            .find_map(|l| l.strip_prefix("SigIgn:"))
            .and_then(|hex| u64::from_str_radix(hex.trim(), 16).ok());
        match ignored {
            Some(ignored) if ignored & mask == mask => return,
            Some(_) => {}
            None => return,
        }
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// `escapeArgument($argument)`.
fn escape_argument(argument: &str) -> String {
    if argument.is_empty() {
        return "\"\"".to_owned();
    }
    if !WINDOWS {
        return format!("'{}'", argument.replace('\'', "'\\''"));
    }
    escape_windows_argument(argument)
}

/// `escapeArgument($argument)` on Windows: quoted for cmd.exe, with
/// `"`, `^`, `%`, `!` and line feeds written as
/// `prepareWindowsCommandLine()` reads them back.
pub fn escape_windows_argument(argument: &str) -> String {
    if argument.is_empty() {
        return "\"\"".to_owned();
    }
    let argument = argument.replace('\0', "?");
    // /[()%!^"<>&|\s[\]=;*?'$]/
    let special = |c: char| {
        "()%!^\"<>&|[]=;*?'$".contains(c) || matches!(c, ' ' | '\t' | '\n' | '\x0b' | '\x0c' | '\r')
    };
    if !argument.contains(special) {
        return argument;
    }
    // preg_replace('/(\\\\+)$/', '$1$1', $argument): `$` is the end, or
    // before a final line feed.
    let (body, tail) = argument
        .strip_suffix('\n')
        .map_or((argument.as_str(), ""), |body| (body, "\n"));
    let trailing = body.len() - body.trim_end_matches('\\').len();
    let argument = format!("{body}{}{tail}", "\\".repeat(trailing));
    let argument = argument
        .replace('"', "\"\"")
        .replace('^', "\"^^\"")
        .replace('%', "\"^%\"")
        .replace('!', "\"^!\"")
        .replace('\n', "!LF!");
    format!("\"{argument}\"")
}

/// `preg_replace('/(\\\\*)"/', '$1$1\\"', $value)`: the backslashes
/// before each `"` doubled, and the `"` escaped.
fn escape_quotes_for_argv(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 8);
    let mut backslashes = 0;
    for c in value.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                out.push_str(&"\\".repeat(backslashes * 2));
                out.push_str("\\\"");
                backslashes = 0;
            }
            c => {
                out.push_str(&"\\".repeat(backslashes));
                out.push(c);
                backslashes = 0;
            }
        }
    }
    out.push_str(&"\\".repeat(backslashes));
    out
}

/// The end of the match of upstream's
/// `/"(?:( [^"%!^]*+ (?: (?: !LF! | "(?:\^[%!^])?+" ) [^"%!^]*+ )++ ) |
/// [^"]*+ )"/x` at `start` (a `"`), and its group 1 when it matched.
fn quoted_segment(s: &[u8], start: usize) -> Option<(usize, Option<(usize, usize)>)> {
    let n = s.len();
    let plain = |mut i: usize| {
        while i < n && !matches!(s[i], b'"' | b'%' | b'!' | b'^') {
            i += 1;
        }
        i
    };
    let mut i = plain(start + 1);
    let mut tokens = 0;
    loop {
        if s[i..].starts_with(b"!LF!") {
            i += 4;
        } else if s.get(i) == Some(&b'"') {
            if s.get(i + 1) == Some(&b'^') && matches!(s.get(i + 2), Some(b'%' | b'!' | b'^')) {
                if s.get(i + 3) != Some(&b'"') {
                    break;
                }
                i += 4;
            } else if s.get(i + 1) == Some(&b'"') {
                i += 2;
            } else {
                break;
            }
        } else {
            break;
        }
        tokens += 1;
        i = plain(i);
    }
    if tokens > 0 && s.get(i) == Some(&b'"') {
        return Some((i + 1, Some((start + 1, i))));
    }
    let close = s[start + 1..].iter().position(|&b| b == b'"')?;
    Some((start + 1 + close + 1, None))
}

/// The variable-substitution part of `prepareWindowsCommandLine($cmd,
/// $env)`: each quoted argument holding `"`, `%`, `!` or a line feed is
/// moved to an environment variable named `$uid` and a counter, read
/// back as `!NAME!` by `cmd.exe /V:ON`.
pub fn substitute_windows_arguments(cmd: &str, env: &mut PhpArray, uid: &str) -> String {
    let bytes = cmd.as_bytes();
    let mut out = String::with_capacity(cmd.len());
    let mut cache: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let mut var_count = 0;
    let mut position = 0;
    let mut search = 0;
    while let Some(offset) = bytes[search..].iter().position(|&b| b == b'"') {
        let start = search + offset;
        let Some((end, group)) = quoted_segment(bytes, start) else {
            break;
        };
        out.push_str(&cmd[position..start]);
        let whole = &cmd[start..end];
        position = end;
        search = end;
        let Some((from, to)) = group else {
            out.push_str(whole);
            continue;
        };
        if let Some(cached) = cache.get(whole) {
            out.push_str(cached);
            continue;
        }
        let value = cmd[from..to].replace('\0', "?");
        if !value.contains(['"', '%', '!', '\n']) {
            out.push('"');
            out.push_str(&value);
            out.push('"');
            continue;
        }
        let value = value
            .replace("!LF!", "\n")
            .replace("\"^!\"", "!")
            .replace("\"^%\"", "%")
            .replace("\"^^\"", "^")
            .replace("\"\"", "\"");
        let value = format!("\"{}\"", escape_quotes_for_argv(&value));
        var_count += 1;
        let var = format!("{uid}{var_count}");
        env.insert(Key::from(var.as_str()), Value::string(value));
        let reference = format!("!{var}!");
        out.push_str(&reference);
        cache.insert(whole.to_owned(), reference);
    }
    out.push_str(&cmd[position..]);
    out
}

/// `$comSpec` of `prepareWindowsCommandLine()`: `cmd.exe` as
/// `ExecutableFinder` finds it, else in `%SystemRoot%\System32`.
fn com_spec() -> String {
    crate::ExecutableFinder::new()
        .find("cmd.exe", None, &[])
        .unwrap_or_else(|| {
            let root = env::getenv("SystemRoot")
                .filter(|r| !r.is_empty())
                .map_or_else(
                    || "C:\\Windows".to_owned(),
                    |r| String::from_utf8_lossy(&r).into_owned(),
                );
            format!("{root}\\System32\\cmd.exe")
        })
}

/// `proc_open()`'s command for Windows: `cmd.exe` and its arguments as
/// they are (`bypass_shell`).
#[cfg(windows)]
fn windows_command_for(program: &str, arguments: &str) -> Command {
    use std::os::windows::process::CommandExt;
    let mut command = Command::new(program);
    command.raw_arg(arguments);
    command
}

#[cfg(not(windows))]
fn windows_command_for(program: &str, arguments: &str) -> Command {
    let mut command = Command::new(program);
    command.arg(arguments);
    command
}

/// The `create_process_group` and `create_new_console` options: a new
/// process group (Unix: `setpgid()`; Windows: `CREATE_NEW_PROCESS_GROUP`)
/// and, on Windows, `CREATE_NEW_CONSOLE`.
#[cfg(unix)]
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "proc_open()'s two options"
)]
fn set_process_flags(command: &mut Command, process_group: bool, _new_console: bool) {
    use std::os::unix::process::CommandExt;
    if process_group {
        command.process_group(0);
    }
}

#[cfg(windows)]
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "proc_open()'s two options"
)]
fn set_process_flags(command: &mut Command, process_group: bool, new_console: bool) {
    use std::os::windows::process::CommandExt;
    const CREATE_NEW_CONSOLE: u32 = 0x10;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;
    let mut flags = 0;
    if process_group {
        flags |= CREATE_NEW_PROCESS_GROUP;
    }
    if new_console {
        flags |= CREATE_NEW_CONSOLE;
    }
    command.creation_flags(flags);
}

#[cfg(not(any(unix, windows)))]
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "proc_open()'s two options"
)]
fn set_process_flags(_command: &mut Command, _process_group: bool, _new_console: bool) {}

/// `'_'.bin2hex(random_bytes(4))`: not all digits, which PHP would make an
/// int key of the environment.
fn random_uid() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    let mixed = nanos ^ std::process::id().rotate_left(16);
    format!("_{mixed:08x}")
}

/// A PHP value as a string, for an environment variable or a command
/// line placeholder.
fn value_string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

impl Process {
    fn from_state(commandline: Commandline) -> Self {
        Self(Arc::new(Mutex::new(State {
            commandline,
            cwd: None,
            env: PhpArray::new(),
            input: None,
            starttime: None,
            last_output_time: None,
            timeout: Some(60.0),
            idle_timeout: None,
            exitcode: None,
            information: None,
            output_disabled: false,
            stdout: TempBuffer::default(),
            stderr: TempBuffer::default(),
            child: None,
            status: Status::Ready,
            incremental_output_offset: 0,
            incremental_error_output_offset: 0,
            tty: false,
            stdio_inherited: false,
            pty: false,
            options: Options::default(),
            ignored_signals: Vec::new(),
            pipes: None,
            sent_signals: BTreeSet::new(),
            start_output: Vec::new(),
            start_reading: None,
            callback_active: false,
            callback: None,
            callback_epoch: 0,
            pending_error: None,
            overrides: None,
        })))
    }

    /// `new Process($command)` with the defaults: the current directory,
    /// the inherited environment, no input and a 60 second timeout.
    pub fn new<I, S>(command: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let process = Self::from_state(Commandline::Array(
            command.into_iter().map(Into::into).collect(),
        ));
        // ZEND_THREAD_SAFE is always defined: PHP takes the current
        // directory at construction.
        process.lock().cwd = getcwd();
        process
    }

    /// `new Process($command, $cwd, $env, $input, $timeout)`.
    pub fn with<I, S>(
        command: I,
        cwd: Option<&str>,
        env: Option<PhpArray>,
        input: Option<Input>,
        timeout: Option<f64>,
    ) -> Result<Self>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let process = Self::new(command);
        process.configure(cwd, env, input, timeout)?;
        Ok(process)
    }

    fn configure(
        &self,
        cwd: Option<&str>,
        env: Option<PhpArray>,
        input: Option<Input>,
        timeout: Option<f64>,
    ) -> Result<()> {
        if let Some(cwd) = cwd {
            self.lock().cwd = Some(cwd.to_owned());
        }
        if let Some(env) = env {
            self.set_env(env);
        }
        self.set_input(input)?;
        self.set_timeout(timeout)?;
        Ok(())
    }

    /// `Process::fromShellCommandline($command)` with the defaults.
    pub fn from_shell_commandline(command: impl Into<String>) -> Self {
        let process = Self::from_state(Commandline::Shell(command.into()));
        process.lock().cwd = getcwd();
        process
    }

    /// `Process::fromShellCommandline($command, $cwd, $env, $input,
    /// $timeout)`.
    pub fn from_shell_commandline_with(
        command: impl Into<String>,
        cwd: Option<&str>,
        env: Option<PhpArray>,
        input: Option<Input>,
        timeout: Option<f64>,
    ) -> Result<Self> {
        let process = Self::from_shell_commandline(command);
        process.configure(cwd, env, input, timeout)?;
        Ok(process)
    }

    /// The methods a subclass (or a test double) answers itself.
    #[must_use]
    pub fn with_overrides(self, overrides: Arc<dyn ProcessOverrides>) -> Self {
        self.lock().overrides = Some(overrides);
        self
    }

    fn overrides(&self) -> Option<Arc<dyn ProcessOverrides>> {
        self.lock().overrides.clone()
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `spl_object_id($process)`: the same number for the clones of one
    /// handle while it lives.
    pub fn object_id(&self) -> usize {
        Arc::as_ptr(&self.0).addr()
    }

    /// Whether two handles are the same PHP object.
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// `__serialize()`: a process cannot be serialized.
    #[expect(clippy::unused_self, reason = "an instance method in PHP")]
    pub fn serialize(&self) -> Result<()> {
        Err(Error::other(
            "BadMethodCallException",
            format!("Cannot serialize {CLASS}"),
        ))
    }

    /// `__unserialize()`: a process cannot be unserialized.
    pub fn unserialize() -> Result<()> {
        Err(Error::other(
            "BadMethodCallException",
            format!("Cannot unserialize {CLASS}"),
        ))
    }

    /// `clone $process`: a new process with the same command and settings,
    /// not started (`__clone()` resets the process data).
    #[must_use]
    pub fn clone_process(&self) -> Self {
        let state = self.lock();
        let clone = Self::from_state(state.commandline.clone());
        {
            let mut new = clone.lock();
            new.cwd.clone_from(&state.cwd);
            new.env = state.env.clone();
            new.input.clone_from(&state.input);
            new.timeout = state.timeout;
            new.idle_timeout = state.idle_timeout;
            new.output_disabled = state.output_disabled;
            new.tty = state.tty;
            new.pty = state.pty;
            new.stdio_inherited = state.stdio_inherited;
            new.options = state.options.clone();
            new.ignored_signals.clone_from(&state.ignored_signals);
            new.overrides.clone_from(&state.overrides);
            new.last_output_time = state.last_output_time;
        }
        clone
    }

    /// The error a callback returned while a status method read the
    /// pipes, if any.
    fn take_pending_error(&self) -> Result<()> {
        let pending = self.lock().pending_error.take();
        match pending {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    /// `run()`: starts the process and waits for it.
    pub fn run(&self) -> Result<i64> {
        self.run_with(None, PhpArray::new())
    }

    /// `run($callback, $env)`.
    pub fn run_with(&self, callback: Option<Callback>, env: PhpArray) -> Result<i64> {
        self.start_with(callback, env)?;
        self.wait()
    }

    /// `mustRun()`: runs the process, and gives a `ProcessFailedException`
    /// when it did not exit with 0.
    pub fn must_run(&self) -> Result<&Self> {
        self.must_run_with(None, PhpArray::new())
    }

    /// `mustRun($callback, $env)`.
    pub fn must_run_with(&self, callback: Option<Callback>, env: PhpArray) -> Result<&Self> {
        if self.run_with(callback, env)? != 0 {
            return Err(Error::process_failed(self));
        }
        Ok(self)
    }

    /// `start()`.
    pub fn start(&self) -> Result<()> {
        self.start_with(None, PhpArray::new())
    }

    /// `start($callback, $env)`: starts the process without waiting.
    #[expect(
        clippy::too_many_lines,
        reason = "Process::start() as upstream writes it"
    )]
    pub fn start_with(&self, callback: Option<Callback>, mut env: PhpArray) -> Result<()> {
        if self.is_running() {
            return Err(Error::runtime("Process is already running."));
        }
        self.take_pending_error()?;

        let mut state = self.lock();
        state.reset_process_data();
        let now = microtime();
        state.starttime = Some(now);
        state.last_output_time = Some(now);
        let has_callback = callback.is_some();
        state.set_callback(callback);
        state.callback_active = true;
        let pipes = Pipes::new(
            WINDOWS,
            state.tty,
            state.pty,
            state.input.clone(),
            !state.output_disabled || has_callback,
            state.stdio_inherited,
        )?;

        // On Windows, environment names compare without case
        // (array_diff_ukey(..., 'strcasecmp')).
        if !state.env.is_empty() {
            for (key, value) in state.env.iter() {
                if !has_key(&env, key) {
                    env.insert(key.clone(), value.clone());
                }
            }
        }
        let mut default_env = default_env();
        let explicit_keys: Vec<Key> = default_env
            .keys()
            .filter(|key| has_key(&env, key))
            .cloned()
            .collect();
        for key in &explicit_keys {
            default_env.remove(key);
        }
        // Vars passed explicitly are not loaded by Dotenv: don't let the
        // child's Dotenv override them
        let dotenv_key = Key::from("SYMFONY_DOTENV_VARS");
        if !env.is_empty()
            && let Some(vars) = default_env.get(&dotenv_key).map(value_string)
        {
            let explicit: Vec<String> = env
                .keys()
                .map(|k| String::from_utf8_lossy(&env::key_bytes(k)).into_owned())
                .collect();
            let kept: Vec<&str> = vars
                .split(',')
                .filter(|v| {
                    !explicit.iter().any(|e| {
                        if WINDOWS {
                            e.eq_ignore_ascii_case(v)
                        } else {
                            e == v
                        }
                    })
                })
                .collect();
            default_env.insert(dotenv_key, Value::string(kept.join(",")));
        }
        env.union(&default_env);

        let commandline = match &state.commandline {
            Commandline::Array(arguments) => Commandline::Array(arguments.clone()),
            Commandline::Shell(command) => match replace_placeholders(command, &env) {
                Ok(command) => Commandline::Shell(command),
                Err(error) => {
                    state.status = Status::Ready;
                    return Err(error);
                }
            },
        };

        // prepareWindowsCommandLine(): cmd.exe runs the command, the
        // arguments it cannot quote are read from variables added to $env.
        let windows_command = WINDOWS.then(|| {
            let line = build_shell_commandline(&commandline);
            let line = substitute_windows_arguments(&line, &mut env, &random_uid());
            let mut arguments = format!("/V:ON /E:ON /D /C ({})", line.replace('\n', " "));
            for (offset, filename) in pipes.files() {
                let filename = php2rs_compatibility_tools::value::path::from_path(filename);
                arguments.push(' ');
                arguments.push_str(&offset.to_string());
                arguments.push_str(">\"");
                arguments.push_str(&String::from_utf8_lossy(&filename));
                arguments.push('"');
            }
            (com_spec(), arguments)
        });

        let mut env_pairs: Vec<(String, String)> = Vec::new();
        for (key, value) in env.iter() {
            if matches!(value, Value::Array(_) | Value::Resource(_))
                || matches!(value, Value::Object(_))
                    && value.to_php_string_or_stringable().is_none()
            {
                continue;
            }
            let name = String::from_utf8_lossy(&env::key_bytes(key)).into_owned();
            if !matches!(value, Value::Bool(false))
                && !["", "argc", "argv", "ARGC", "ARGV"].contains(&name.as_str())
                && !name.contains('=')
                && !name.contains('\0')
            {
                let value = value
                    .to_php_string_or_stringable()
                    .map_or_default(|s| s.to_string_lossy().into_owned());
                env_pairs.push((name, value));
            }
        }

        if WINDOWS {
            let pairs: Vec<String> = env_pairs.iter().map(|(k, v)| format!("{k}={v}")).collect();
            let pairs: Vec<&str> = pairs.iter().map(String::as_str).collect();
            if let Err(error) = Self::validate_windows_env_block_size(&pairs) {
                state.status = Status::Ready;
                return Err(error);
            }
            // A Windows environment holds one variable per name, case
            // ignored; the child of proc_open() sees the later one.
            let mut kept: Vec<(String, String)> = Vec::with_capacity(env_pairs.len());
            for (name, value) in env_pairs {
                kept.retain(|(other, _)| !other.eq_ignore_ascii_case(&name));
                kept.push((name, value));
            }
            env_pairs = kept;
        }

        let cwd = state.cwd.clone().unwrap_or_default();
        if !php2rs_compatibility_tools::value::path::to_path(cwd.as_bytes())
            .is_some_and(|p| p.is_dir())
        {
            state.status = Status::Ready;
            return Err(Error::runtime(format!(
                "The provided cwd \"{cwd}\" does not exist."
            )));
        }

        let ignored: Vec<String> = state.ignored_signals.iter().map(i64::to_string).collect();
        let process_group = state
            .options
            .create_process_group
            .as_ref()
            .is_some_and(Value::is_truthy);
        let new_console = state
            .options
            .create_new_console
            .as_ref()
            .is_some_and(Value::is_truthy);
        let mut pipes = pipes;
        let spawn =
            |command_line: &Commandline| -> std::io::Result<(Child, Option<std::fs::File>)> {
                let descriptors = pipes.descriptors()?;
                let mut command = match (command_line, &windows_command) {
                    (_, Some((program, arguments))) => windows_command_for(program, arguments),
                    (line, None) => match line {
                        Commandline::Array(arguments) if ignored.is_empty() => {
                            let mut command =
                                Command::new(arguments.first().map_or("", String::as_str));
                            command.args(arguments.iter().skip(1));
                            command
                        }
                        Commandline::Array(arguments) => {
                            let mut command = Command::new("/bin/sh");
                            command
                                .arg("-c")
                                .arg(format!("trap '' {}; exec \"$@\"", ignored.join(" ")))
                                .arg("sh")
                                .args(arguments);
                            command
                        }
                        Commandline::Shell(line) => {
                            let mut command = Command::new("/bin/sh");
                            if ignored.is_empty() {
                                command.arg("-c").arg(line);
                            } else {
                                command
                                    .arg("-c")
                                    .arg(format!("trap '' {}; {line}", ignored.join(" ")));
                            }
                            command
                        }
                    },
                };
                command
                    .current_dir(
                        php2rs_compatibility_tools::value::path::to_path(cwd.as_bytes())
                            .unwrap_or_default(),
                    )
                    .env_clear()
                    .envs(env_pairs.iter().map(|(k, v)| (k.as_str(), v.as_str())))
                    .stdin(descriptors.stdin)
                    .stdout(descriptors.stdout)
                    .stderr(descriptors.stderr);
                set_process_flags(&mut command, process_group, new_console);
                let child = command.spawn()?;
                Ok((child, descriptors.master))
            };
        let spawned = match spawn(&commandline) {
            Ok(spawned) => Ok(spawned),
            // Ensure array vs string commands behave the same
            Err(_) if !WINDOWS && matches!(commandline, Commandline::Array(_)) => spawn(
                &Commandline::Shell(format!("exec {}", build_shell_commandline(&commandline))),
            ),
            Err(error) => Err(error),
        };
        let (mut child, master) = match spawned {
            Ok(spawned) => spawned,
            Err(error) => {
                state.status = Status::Ready;
                drop(state);
                return Err(Error::process_start_failed(self, Some(&error.to_string())));
            }
        };
        if !state.ignored_signals.is_empty() {
            wait_for_ignored_signals(&mut child, &state.ignored_signals);
        }
        pipes.attach(&mut child, master);
        state.pipes = Some(pipes);
        state.child = Some(child);
        state.status = Status::Started;
        let tty = state.tty;
        drop(state);

        if tty {
            return Ok(());
        }
        // updateStatus() can already read some output: keep it for the callback of wait() or waitUntil(), which is not known yet
        self.lock().start_reading = Some(has_callback);
        let result = self.update_status(false);
        self.lock().start_reading = None;
        result?;
        self.check_timeout()
    }

    /// `restart($callback, $env)`: starts a clone of this process.
    pub fn restart(&self, callback: Option<Callback>, env: PhpArray) -> Result<Self> {
        if self.is_running() {
            return Err(Error::runtime("Process is already running."));
        }
        let process = self.clone_process();
        process.start_with(callback, env)?;
        Ok(process)
    }

    /// `wait()`.
    pub fn wait(&self) -> Result<i64> {
        self.wait_with(None)
    }

    /// `wait($callback)`: waits for the process to terminate.
    pub fn wait_with(&self, callback: Option<Callback>) -> Result<i64> {
        self.require_process_is_started("wait")?;
        self.take_pending_error()?;
        let start_output = std::mem::take(&mut self.lock().start_output);

        if let Some(mut callback) = callback {
            let have_read_support = self
                .lock()
                .pipes
                .as_ref()
                .is_some_and(Pipes::have_read_support);
            if !have_read_support {
                self.stop(0.0, None);
                return Err(Error::logic(
                    "Pass the callback to the \"Process::start\" method or call enableOutput to use a callback with \"Process::wait\".",
                ));
            }
            let result = start_output
                .iter()
                .filter(|(_, _, passed_to_start_callback)| !passed_to_start_callback)
                .try_for_each(|(kind, data, _)| callback(kind, data).map(drop));
            let mut state = self.lock();
            if state.status == Status::Started {
                state.set_callback(Some(callback));
            }
            drop(state);
            result?;
        }

        self.update_status(false)?;

        loop {
            self.check_timeout()?;
            let running = self.is_running()
                && (WINDOWS || self.lock().pipes.as_ref().is_some_and(Pipes::are_open));
            self.take_pending_error()?;
            self.read_pipes(running)?;
            if !running {
                break;
            }
        }

        // Once its pipes are closed, the process is usually only a few microseconds away from exiting.
        // Start polling with short sleeps so a short command does not wait a whole millisecond for nothing.
        let mut sleep = 10;
        while self.is_running() {
            self.take_pending_error()?;
            self.check_timeout()?;
            std::thread::sleep(Duration::from_micros(sleep));
            sleep = (2 * sleep).min(1000);
        }
        self.take_pending_error()?;

        let state = self.lock();
        if let Some(information) = state.information
            && information.signaled
            && !state.sent_signals.contains(&information.termsig)
        {
            drop(state);
            return Err(Error::process_signaled(self));
        }
        Ok(state.exitcode.unwrap_or(-1))
    }

    /// `waitUntil($callback)`: waits until the callback returns `true` for
    /// some output, or the process ends (`false`).
    pub fn wait_until(&self, callback: Callback) -> Result<bool> {
        self.require_output_is_readable()?;
        self.require_process_is_started("waitUntil")?;
        self.take_pending_error()?;

        let ready = Arc::new(AtomicBool::new(false));
        let until: Arc<Mutex<Option<Callback>>> = Arc::new(Mutex::new(Some(callback)));
        let previous: Arc<Mutex<Option<Callback>>> = Arc::new(Mutex::new(None));
        // updateStatus() and isRunning() read the pipes and pass the output
        // to $this->callback: forward it to $callback too so that no
        // output is missed
        let epoch = {
            let mut state = self.lock();
            *previous.lock().unwrap_or_else(PoisonError::into_inner) = state.callback.take();
            let ready = Arc::clone(&ready);
            let until = Arc::clone(&until);
            let previous = Arc::clone(&previous);
            state.set_callback(Some(Box::new(move |kind: &str, data: &[u8]| {
                let mut previous_callback = previous
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .take();
                let result = previous_callback.as_mut().map(|c| c(kind, data));
                put_back(&previous, previous_callback);
                if let Some(result) = result {
                    result?;
                }
                let mut until_callback =
                    until.lock().unwrap_or_else(PoisonError::into_inner).take();
                let result = until_callback.as_mut().map(|c| c(kind, data));
                put_back(&until, until_callback);
                let found = result.transpose()?.unwrap_or(false);
                let is_ready = found || ready.load(Ordering::SeqCst);
                ready.store(is_ready, Ordering::SeqCst);
                Ok(is_ready)
            })));
            state.callback_epoch
        };

        let result = self.wait_until_loop(&until, &ready);

        // close() unsets the callback once the process is terminated
        let mut state = self.lock();
        if state.callback_epoch == epoch {
            let previous = previous
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take();
            state.set_callback(previous);
        }
        result
    }

    fn wait_until_loop(
        &self,
        until: &Arc<Mutex<Option<Callback>>>,
        ready: &AtomicBool,
    ) -> Result<bool> {
        let start_output = std::mem::take(&mut self.lock().start_output);
        for (kind, data, _) in start_output {
            let mut until_callback = until.lock().unwrap_or_else(PoisonError::into_inner).take();
            let result = until_callback.as_mut().map(|c| c(kind, &data));
            put_back(until, until_callback);
            if result.transpose()?.unwrap_or(false) {
                ready.store(true, Ordering::SeqCst);
            }
        }

        self.update_status(false)?;
        self.take_pending_error()?;
        let have_read_support = self
            .lock()
            .pipes
            .as_ref()
            .is_some_and(Pipes::have_read_support);
        if !have_read_support {
            self.stop(0.0, None);
            return Err(Error::logic(
                "Pass the callback to the \"Process::start\" method or call enableOutput to use a callback with \"Process::waitUntil\".",
            ));
        }
        loop {
            self.check_timeout()?;
            // On Windows, the output files stay open until the process ends
            let running = if WINDOWS {
                self.is_running()
            } else {
                self.lock().pipes.as_ref().is_some_and(Pipes::are_open)
            };
            self.write_input()?;
            let blocking = running && !ready.load(Ordering::SeqCst);
            let output = self
                .lock()
                .pipes
                .as_mut()
                .map_or_else(Vec::new, |pipes| pipes.read(blocking));
            self.dispatch(output)?;
            if ready.load(Ordering::SeqCst) {
                return Ok(true);
            }
            if !running {
                return Ok(false);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// The check of `waitUntil()` and `getIterator()`.
    fn require_output_is_readable(&self) -> Result<()> {
        if self.is_stdio_inherited() {
            return Err(Error::logic(
                "The output cannot be read while the standard streams are inherited.",
            ));
        }
        Ok(())
    }

    /// `getPid()`: the process id while it runs.
    pub fn get_pid(&self) -> Option<u32> {
        if self.is_running() {
            self.lock().information.map(|i| i.pid)
        } else {
            None
        }
    }

    /// `signal($signal)`: sends a POSIX signal to the process.
    pub fn signal(&self, signal: i64) -> Result<&Self> {
        self.do_signal(signal, true)?;
        Ok(self)
    }

    /// `disableOutput()`.
    pub fn disable_output(&self) -> Result<&Self> {
        if self.is_running() {
            return Err(Error::runtime(
                "Disabling output while the process is running is not possible.",
            ));
        }
        let mut state = self.lock();
        if state.idle_timeout.is_some() {
            return Err(Error::logic(
                "Output cannot be disabled while an idle timeout is set.",
            ));
        }
        state.output_disabled = true;
        Ok(self)
    }

    /// `enableOutput()`.
    pub fn enable_output(&self) -> Result<&Self> {
        if self.is_running() {
            return Err(Error::runtime(
                "Enabling output while the process is running is not possible.",
            ));
        }
        self.lock().output_disabled = false;
        Ok(self)
    }

    /// `isOutputDisabled()`.
    pub fn is_output_disabled(&self) -> bool {
        if let Some(answer) = self.overrides().and_then(|o| o.is_output_disabled()) {
            return answer;
        }
        self.lock().output_disabled
    }

    /// `getOutput()`: the current output of the process (STDOUT).
    pub fn get_output(&self) -> Result<String> {
        if let Some(answer) = self.overrides().and_then(|o| o.get_output()) {
            return Ok(answer);
        }
        Ok(String::from_utf8_lossy(&self.get_output_bytes()?).into_owned())
    }

    /// `getOutput()` as bytes.
    pub fn get_output_bytes(&self) -> Result<Vec<u8>> {
        self.read_pipes_for_output("getOutput", false)?;
        Ok(self.lock().stdout.contents_from(0))
    }

    /// `getIncrementalOutput()`: the output since the last call.
    pub fn get_incremental_output(&self) -> Result<String> {
        self.read_pipes_for_output("getIncrementalOutput", false)?;
        let mut state = self.lock();
        let offset = state.incremental_output_offset;
        let latest = state.stdout.contents_from(offset);
        state.incremental_output_offset = state.stdout.position;
        Ok(String::from_utf8_lossy(&latest).into_owned())
    }

    /// `getIterator($flags)`: the output as it comes (a generator of
    /// `[type, data]` pairs).
    pub fn get_iterator(&self, flags: i64) -> ProcessIterator {
        ProcessIterator {
            process: self.clone(),
            clear_output: flags & ITER_KEEP_OUTPUT == 0,
            blocking: flags & ITER_NON_BLOCKING == 0,
            yield_out: flags & ITER_SKIP_OUT == 0,
            yield_err: flags & ITER_SKIP_ERR == 0,
            phase: Phase::Start,
            out_found: false,
            err_found: false,
        }
    }

    /// `clearOutput()`.
    pub fn clear_output(&self) -> &Self {
        let mut state = self.lock();
        state.stdout.clear();
        state.incremental_output_offset = 0;
        self
    }

    /// `getErrorOutput()`: the current error output (STDERR).
    pub fn get_error_output(&self) -> Result<String> {
        if let Some(answer) = self.overrides().and_then(|o| o.get_error_output()) {
            return Ok(answer);
        }
        self.read_pipes_for_output("getErrorOutput", false)?;
        Ok(String::from_utf8_lossy(&self.lock().stderr.contents_from(0)).into_owned())
    }

    /// `getIncrementalErrorOutput()`.
    pub fn get_incremental_error_output(&self) -> Result<String> {
        self.read_pipes_for_output("getIncrementalErrorOutput", false)?;
        let mut state = self.lock();
        let offset = state.incremental_error_output_offset;
        let latest = state.stderr.contents_from(offset);
        state.incremental_error_output_offset = state.stderr.position;
        Ok(String::from_utf8_lossy(&latest).into_owned())
    }

    /// `clearErrorOutput()`.
    pub fn clear_error_output(&self) -> &Self {
        let mut state = self.lock();
        state.stderr.clear();
        state.incremental_error_output_offset = 0;
        self
    }

    /// `getExitCode()`: `None` until the process terminated.
    pub fn get_exit_code(&self) -> Option<i64> {
        if let Some(answer) = self.overrides().and_then(|o| o.get_exit_code()) {
            return answer;
        }
        self.update_status_keeping_error();
        self.lock().exitcode
    }

    /// `getExitCodeText()`.
    pub fn get_exit_code_text(&self) -> Option<String> {
        if let Some(answer) = self.overrides().and_then(|o| o.get_exit_code_text()) {
            return answer;
        }
        let exitcode = self.get_exit_code()?;
        Some(
            exit_code_text(exitcode)
                .unwrap_or("Unknown error")
                .to_owned(),
        )
    }

    /// Sets `$exitcode` as a test reads it through reflection.
    #[doc(hidden)]
    pub fn set_exit_code_for_test(&self, exitcode: Option<i64>) {
        self.lock().exitcode = exitcode;
    }

    /// `isSuccessful()`.
    pub fn is_successful(&self) -> bool {
        if let Some(answer) = self.overrides().and_then(|o| o.is_successful()) {
            return answer;
        }
        self.get_exit_code() == Some(0)
    }

    /// `hasBeenSignaled()`.
    pub fn has_been_signaled(&self) -> Result<bool> {
        self.require_process_is_terminated("hasBeenSignaled")?;
        Ok(self.lock().information.is_some_and(|i| i.signaled))
    }

    /// `getTermSignal()`.
    pub fn get_term_signal(&self) -> Result<i64> {
        self.require_process_is_terminated("getTermSignal")?;
        Ok(self.lock().information.map_or(0, |i| i.termsig))
    }

    /// `hasBeenStopped()`.
    pub fn has_been_stopped(&self) -> Result<bool> {
        self.require_process_is_terminated("hasBeenStopped")?;
        Ok(self.lock().information.is_some_and(|i| i.stopped))
    }

    /// `getStopSignal()`.
    pub fn get_stop_signal(&self) -> Result<i64> {
        self.require_process_is_terminated("getStopSignal")?;
        Ok(self.lock().information.map_or(0, |i| i.stopsig))
    }

    /// `isRunning()`.
    pub fn is_running(&self) -> bool {
        if self.lock().status != Status::Started {
            return false;
        }
        self.update_status_keeping_error();
        self.lock().information.is_some_and(|i| i.running)
    }

    /// `isStarted()`.
    pub fn is_started(&self) -> bool {
        self.lock().status != Status::Ready
    }

    /// `isTerminated()`.
    pub fn is_terminated(&self) -> bool {
        self.update_status_keeping_error();
        self.lock().status == Status::Terminated
    }

    /// `getStatus()`.
    pub fn get_status(&self) -> Status {
        self.update_status_keeping_error();
        self.lock().status
    }

    /// `stop($timeout, $signal)`: sends SIGTERM, then after `timeout`
    /// seconds `signal` (SIGKILL by default).
    pub fn stop(&self, timeout: f64, signal: Option<i64>) -> Option<i64> {
        let deadline = microtime() + timeout;
        if self.is_running() {
            // given SIGTERM may not be defined and that "proc_terminate"
            // uses the constant value and not the constant itself, we use
            // the same here
            let _ = self.do_signal(15, false);
            loop {
                std::thread::sleep(Duration::from_millis(1));
                if !(self.is_running() && microtime() < deadline) {
                    break;
                }
            }
            if self.is_running() {
                // Avoid exception here: process is supposed to be running,
                // but it might have stopped just after this line. In any
                // case, let's silently discard the error, we cannot do
                // anything.
                let _ = self.do_signal(signal.filter(|s| *s != 0).unwrap_or(9), false);
            }
        }
        if self.is_running() {
            self.lock().close();
        }
        self.lock().exitcode
    }

    /// `addOutput($line)`.
    pub fn add_output(&self, line: &str) {
        self.add_output_of(OUT, line.as_bytes());
    }

    /// `addErrorOutput($line)`.
    pub fn add_error_output(&self, line: &str) {
        self.add_output_of(ERR, line.as_bytes());
    }

    fn add_output_of(&self, kind: &str, data: &[u8]) {
        self.lock().add_output(kind, data);
    }

    /// `getLastOutputTime()`.
    pub fn get_last_output_time(&self) -> Option<f64> {
        self.lock().last_output_time
    }

    /// `getCommandLine()`.
    pub fn get_command_line(&self) -> String {
        build_shell_commandline(&self.lock().commandline)
    }

    /// `getTimeout()`.
    pub fn get_timeout(&self) -> Option<f64> {
        self.lock().timeout
    }

    /// `getIdleTimeout()`.
    pub fn get_idle_timeout(&self) -> Option<f64> {
        self.lock().idle_timeout
    }

    /// `setTimeout($timeout)`: `None` or 0 for no timeout.
    pub fn set_timeout(&self, timeout: Option<f64>) -> Result<&Self> {
        let timeout = validate_timeout(timeout)?;
        self.lock().timeout = timeout;
        Ok(self)
    }

    /// `setIdleTimeout($timeout)`.
    pub fn set_idle_timeout(&self, timeout: Option<f64>) -> Result<&Self> {
        let mut state = self.lock();
        if timeout.is_some() && state.output_disabled {
            return Err(Error::logic(
                "Idle timeout cannot be set while the output is disabled.",
            ));
        }
        if timeout.is_some() && state.stdio_inherited {
            return Err(Error::logic(
                "Idle timeout cannot be set while the standard streams are inherited.",
            ));
        }
        state.idle_timeout = validate_timeout(timeout)?;
        Ok(self)
    }

    /// `setTty($tty)`.
    pub fn set_tty(&self, tty: bool) -> Result<&Self> {
        if WINDOWS && tty {
            return Err(Error::runtime(
                "TTY mode is not supported on Windows platform.",
            ));
        }
        if tty && self.is_stdio_inherited() {
            return Err(Error::logic(
                "TTY mode cannot be enabled while the standard streams are inherited.",
            ));
        }
        if tty && !Self::is_tty_supported() {
            return Err(Error::runtime(
                "TTY mode requires /dev/tty to be read/writable.",
            ));
        }
        self.lock().tty = tty;
        Ok(self)
    }

    /// `isTty()`.
    pub fn is_tty(&self) -> bool {
        self.lock().tty
    }

    /// `setPty($bool)`.
    pub fn set_pty(&self, pty: bool) -> &Self {
        self.lock().pty = pty;
        self
    }

    /// `isPty()`.
    pub fn is_pty(&self) -> bool {
        self.lock().pty
    }

    /// `inheritStdio()`: the process inherits the standard input, output
    /// and error of the current process, like a command run from a shell
    /// script.
    ///
    /// The output is neither captured nor passed to callbacks, and the
    /// process sees the terminal the current process is attached to, if
    /// any. When an input is set, it is written to the standard input of
    /// the process instead of inheriting it.
    ///
    /// The process runs in the process group of the current process:
    /// signals sent by the terminal (e.g. Ctrl+C) reach both processes.
    pub fn inherit_stdio(&self) -> Result<&Self> {
        if self.is_running() {
            return Err(Error::runtime(
                "Inheriting the standard streams while the process is running is not possible.",
            ));
        }
        let mut state = self.lock();
        if state.tty {
            return Err(Error::logic(
                "The standard streams cannot be inherited while the TTY mode is enabled.",
            ));
        }
        if state.idle_timeout.is_some() {
            return Err(Error::logic(
                "The standard streams cannot be inherited while an idle timeout is set.",
            ));
        }
        state.stdio_inherited = true;
        Ok(self)
    }

    /// `isStdioInherited()`.
    pub fn is_stdio_inherited(&self) -> bool {
        self.lock().stdio_inherited
    }

    /// `getWorkingDirectory()`.
    pub fn get_working_directory(&self) -> Option<String> {
        if let Some(answer) = self.overrides().and_then(|o| o.get_working_directory()) {
            return answer;
        }
        let cwd = self.lock().cwd.clone();
        // getcwd() will return false if any one of the parent directories
        // does not have the readable or search mode set, even if the
        // current directory does
        cwd.or_else(getcwd)
    }

    /// `setWorkingDirectory($cwd)`.
    pub fn set_working_directory(&self, cwd: impl Into<String>) -> &Self {
        self.lock().cwd = Some(cwd.into());
        self
    }

    /// `getEnv()`.
    pub fn get_env(&self) -> PhpArray {
        self.lock().env.clone()
    }

    /// `setEnv($env)`: the variables to set, over the inherited ones; a
    /// `false` value removes a variable.
    pub fn set_env(&self, env: PhpArray) -> &Self {
        self.lock().env = env;
        self
    }

    /// `getInput()`.
    pub fn get_input(&self) -> Option<Input> {
        self.lock().input.clone()
    }

    /// `setInput($input)`.
    pub fn set_input(&self, input: Option<Input>) -> Result<&Self> {
        if self.is_running() {
            return Err(Error::logic(
                "Input cannot be set while the process is running.",
            ));
        }
        self.lock().input = input;
        Ok(self)
    }

    /// `setInput($input)` for a PHP value: a string, a scalar, a stream
    /// resource or `null`.
    pub fn set_input_value(&self, input: &Value) -> Result<&Self> {
        if self.is_running() {
            return Err(Error::logic(
                "Input cannot be set while the process is running.",
            ));
        }
        let input = validate_input(&format!("{CLASS}::setInput"), input)?;
        self.lock().input = input;
        Ok(self)
    }

    /// `checkTimeout()`: stops the process and gives a
    /// `ProcessTimedOutException` when a timeout is exceeded.
    pub fn check_timeout(&self) -> Result<()> {
        let (timeout, idle_timeout, starttime, last_output_time) = {
            let state = self.lock();
            if state.status != Status::Started {
                return Ok(());
            }
            (
                state.timeout,
                state.idle_timeout,
                state.starttime,
                state.last_output_time,
            )
        };
        let now = microtime();
        if let Some(timeout) = timeout
            && timeout < now - starttime.unwrap_or(now)
        {
            self.stop(0.0, None);
            return Err(Error::process_timed_out(self, TYPE_GENERAL));
        }
        if let Some(idle_timeout) = idle_timeout
            && idle_timeout < now - last_output_time.unwrap_or(now)
        {
            self.stop(0.0, None);
            return Err(Error::process_timed_out(self, TYPE_IDLE));
        }
        Ok(())
    }

    /// `getStartTime()`.
    pub fn get_start_time(&self) -> Result<f64> {
        if !self.is_started() {
            return Err(Error::logic(
                "Start time is only available after process start.",
            ));
        }
        Ok(self.lock().starttime.unwrap_or_default())
    }

    /// `setOptions($options)`: `blocking_pipes`, `create_process_group`
    /// and `create_new_console`.
    pub fn set_options(&self, options: &PhpArray) -> Result<()> {
        if self.is_running() {
            return Err(Error::runtime(
                "Setting options while the process is running is not possible.",
            ));
        }
        let mut state = self.lock();
        let default_options = state.options.clone();
        let existing_options = [
            "blocking_pipes",
            "create_process_group",
            "create_new_console",
        ];
        for (key, value) in options.iter() {
            let name = String::from_utf8_lossy(&env::key_bytes(key)).into_owned();
            match name.as_str() {
                "blocking_pipes" => state.options.blocking_pipes = Some(value.clone()),
                "create_process_group" => state.options.create_process_group = Some(value.clone()),
                "create_new_console" => state.options.create_new_console = Some(value.clone()),
                _ => {
                    state.options = default_options;
                    return Err(Error::logic(format!(
                        "Invalid option \"{name}\" passed to \"{CLASS}::setOptions()\". Supported options are \"{}\".",
                        existing_options.join("\", \"")
                    )));
                }
            }
        }
        Ok(())
    }

    /// `setIgnoredSignals($signals)`: signals the child does not receive.
    pub fn set_ignored_signals(&self, signals: Vec<i64>) -> Result<()> {
        if self.is_running() {
            return Err(Error::runtime(
                "Setting ignored signals while the process is running is not possible.",
            ));
        }
        self.lock().ignored_signals = signals;
        Ok(())
    }

    /// `Process::isTtySupported()`: STDOUT is a terminal and `/dev/tty` is
    /// writable.
    pub fn is_tty_supported() -> bool {
        use std::io::IsTerminal;
        !WINDOWS
            && std::io::stdout().is_terminal()
            && std::fs::OpenOptions::new()
                .write(true)
                .open("/dev/tty")
                .is_ok()
    }

    /// `Process::isPtySupported()`.
    pub fn is_pty_supported() -> bool {
        crate::pipes::is_pty_supported()
    }

    /// `updateStatus($blocking)`.
    fn update_status(&self, blocking: bool) -> Result<()> {
        let running = {
            let mut state = self.lock();
            if state.status != Status::Started {
                return Ok(());
            }
            if state.information.is_none_or(|i| i.running) {
                let information = state.proc_get_status();
                state.information = Some(information);
            }
            state.information.is_some_and(|i| i.running)
        };
        self.write_input()?;
        let output = {
            let mut state = self.lock();
            // an input callback can check the status too, when the child just exited
            if state.status != Status::Started {
                return Ok(());
            }
            match state.pipes.as_mut() {
                Some(pipes) => {
                    let output = pipes.read(running && blocking);
                    if running {
                        output
                    } else {
                        pipes.read_remaining(output)
                    }
                }
                None => Vec::new(),
            }
        };
        let mut read = !output.is_empty();
        self.dispatch(output)?;
        if !running {
            // A read returns at most a bounded amount of output: read the rest before the pipes are closed
            while read {
                let output = self
                    .lock()
                    .pipes
                    .as_mut()
                    .map_or_else(Vec::new, |pipes| pipes.read_remaining(Vec::new()));
                read = !output.is_empty();
                self.dispatch(output)?;
            }
            self.lock().close();
        }
        Ok(())
    }

    /// `updateStatus(false)` for the methods that return no error: a
    /// callback's error is kept for the next method that does.
    fn update_status_keeping_error(&self) {
        if let Err(error) = self.update_status(false) {
            let mut state = self.lock();
            if state.pending_error.is_none() {
                state.pending_error = Some(error);
            }
        }
    }

    /// `readPipesForOutput($caller, $blocking)`.
    fn read_pipes_for_output(&self, caller: &str, blocking: bool) -> Result<()> {
        if self.lock().output_disabled {
            return Err(Error::logic("Output has been disabled."));
        }
        self.require_process_is_started(caller)?;
        self.update_status(blocking)
    }

    /// `readPipes($blocking, $close)`.
    fn read_pipes(&self, blocking: bool) -> Result<()> {
        self.write_input()?;
        let output = self
            .lock()
            .pipes
            .as_mut()
            .map_or_else(Vec::new, |pipes| pipes.read(blocking));
        self.dispatch(output)
    }

    /// Writes the next part of the input, without the process's lock: the
    /// input's callbacks can call any of its methods.
    fn write_input(&self) -> Result<()> {
        let input = self.lock().pipes.as_ref().map(Pipes::input);
        input.map_or(Ok(()), |input| input.write())
    }

    /// Passes output to the callback `buildCallback()` makes: the output
    /// buffers (unless output is disabled), then the callable.
    fn dispatch(&self, output: Vec<(usize, Vec<u8>)>) -> Result<()> {
        for (fd, data) in output {
            let kind = if fd == 1 { OUT } else { ERR };
            let (callback, epoch) = {
                let mut state = self.lock();
                if let Some(passed_to_start_callback) = state.start_reading {
                    state
                        .start_output
                        .push((kind, data.clone(), passed_to_start_callback));
                }
                if !state.output_disabled {
                    state.add_output(kind, &data);
                }
                (state.callback.take(), state.callback_epoch)
            };
            if let Some(mut callback) = callback {
                let result = callback(kind, &data);
                let mut state = self.lock();
                if state.callback_epoch == epoch && state.callback.is_none() {
                    state.callback = Some(callback);
                }
                drop(state);
                result?;
            }
        }
        Ok(())
    }

    /// `doSignal($signal, $throwException)`.
    fn do_signal(&self, signal: i64, throw_exception: bool) -> Result<bool> {
        let Some(pid) = self.get_pid() else {
            if throw_exception {
                return Err(Error::logic("Cannot send signal on a non running process."));
            }
            return Ok(false);
        };
        if WINDOWS {
            let (ok, output) = taskkill(pid);
            if !ok && self.is_running() {
                if throw_exception {
                    return Err(Error::runtime(format!(
                        "Unable to kill the process ({}).",
                        output.join(" ")
                    )));
                }
                return Ok(false);
            }
        } else if !send_signal(pid, signal) {
            if throw_exception {
                return Err(Error::runtime(format!(
                    "Error while sending signal \"{signal}\"."
                )));
            }
            return Ok(false);
        }
        self.lock().sent_signals.insert(signal);
        Ok(true)
    }

    fn require_process_is_started(&self, function_name: &str) -> Result<()> {
        if !self.is_started() {
            return Err(Error::logic(format!(
                "Process must be started before calling \"{function_name}()\"."
            )));
        }
        Ok(())
    }

    fn require_process_is_terminated(&self, function_name: &str) -> Result<()> {
        if !self.is_terminated() {
            return Err(Error::logic(format!(
                "Process must be terminated before calling \"{function_name}()\"."
            )));
        }
        Ok(())
    }

    /// `validateWindowsEnvBlockSize($envPairs)`: the size of a Windows
    /// environment block in UTF-16 code units, against Windows' limit.
    /// The port does not build Windows environment blocks; this is the
    /// check alone.
    pub fn validate_windows_env_block_size(env_pairs: &[&str]) -> Result<()> {
        let block = format!("{}\0", env_pairs.join("\0"));
        let block_length = block.encode_utf16().count() + 1;
        if block_length > WINDOWS_ENV_BLOCK_MAX_LENGTH {
            return Err(Error::invalid_argument(format!(
                "The environment block size ({block_length}) exceeds the Windows limit of {WINDOWS_ENV_BLOCK_MAX_LENGTH} UTF-16 code units."
            )));
        }
        Ok(())
    }
}

fn put_back(slot: &Mutex<Option<Callback>>, callback: Option<Callback>) {
    let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
    if slot.is_none() {
        *slot = callback;
    }
}

impl State {
    /// `resetProcessData()`.
    fn reset_process_data(&mut self) {
        self.starttime = None;
        self.set_callback(None);
        self.callback_active = false;
        self.exitcode = None;
        self.information = None;
        self.stdout = TempBuffer::default();
        self.stderr = TempBuffer::default();
        if let Some(mut child) = self.child.take() {
            let _ = child.try_wait();
        }
        self.pipes = None;
        self.sent_signals.clear();
        self.start_output.clear();
        self.start_reading = None;
        self.status = Status::Ready;
        self.incremental_output_offset = 0;
        self.incremental_error_output_offset = 0;
        self.pending_error = None;
    }

    fn set_callback(&mut self, callback: Option<Callback>) {
        self.callback = callback;
        self.callback_epoch += 1;
    }

    /// `addOutput()` / `addErrorOutput()`.
    fn add_output(&mut self, kind: &str, data: &[u8]) {
        self.last_output_time = Some(microtime());
        if kind == OUT {
            let offset = self.incremental_output_offset;
            self.stdout.append(data, offset);
        } else {
            let offset = self.incremental_error_output_offset;
            self.stderr.append(data, offset);
        }
    }

    /// `proc_get_status()`.
    fn proc_get_status(&mut self) -> ProcessInformation {
        let Some(child) = self.child.as_mut() else {
            return ProcessInformation {
                exitcode: -1,
                ..ProcessInformation::default()
            };
        };
        let pid = child.id();
        match child.try_wait() {
            Ok(None) => ProcessInformation {
                running: true,
                pid,
                exitcode: -1,
                ..ProcessInformation::default()
            },
            Ok(Some(status)) => {
                #[cfg(unix)]
                let signal = {
                    use std::os::unix::process::ExitStatusExt;
                    status.signal()
                };
                #[cfg(not(unix))]
                let signal: Option<i32> = None;
                match (status.code(), signal) {
                    (Some(code), _) => ProcessInformation {
                        pid,
                        exitcode: i64::from(code),
                        ..ProcessInformation::default()
                    },
                    (None, Some(signal)) => ProcessInformation {
                        pid,
                        exitcode: -1,
                        signaled: true,
                        termsig: i64::from(signal),
                        ..ProcessInformation::default()
                    },
                    (None, None) => ProcessInformation {
                        pid,
                        exitcode: -1,
                        ..ProcessInformation::default()
                    },
                }
            }
            Err(_) => ProcessInformation {
                pid,
                exitcode: -1,
                ..ProcessInformation::default()
            },
        }
    }

    /// `close()`.
    fn close(&mut self) -> i64 {
        if let Some(pipes) = self.pipes.as_mut() {
            pipes.close();
        }
        if let Some(mut child) = self.child.take() {
            let _ = child.wait();
        }
        let information = self.information.unwrap_or_default();
        let mut exitcode = information.exitcode;
        self.status = Status::Terminated;
        if exitcode == -1 && information.signaled && information.termsig > 0 {
            // if process has been signaled, no exitcode but a valid
            // termsig, apply Unix convention
            exitcode = 128 + information.termsig;
        }
        self.exitcode = Some(exitcode);
        // Free memory from self-reference callback created by
        // buildCallback
        self.set_callback(None);
        self.callback_active = false;
        exitcode
    }
}

/// `validateTimeout($timeout)`.
fn validate_timeout(timeout: Option<f64>) -> Result<Option<f64>> {
    let timeout = timeout.unwrap_or(0.0);
    if timeout == 0.0 {
        Ok(None)
    } else if timeout < 0.0 {
        Err(Error::invalid_argument(
            "The timeout value must be a valid positive integer or float number.",
        ))
    } else {
        Ok(Some(timeout))
    }
}

/// `buildShellCommandline($commandline)`. On Windows the executable of
/// an array command without a path is looked up with `ExecutableFinder`
/// (not in the current directory, which could be untrusted).
fn build_shell_commandline(commandline: &Commandline) -> String {
    match commandline {
        Commandline::Shell(command) => command.clone(),
        Commandline::Array(arguments) => {
            let mut arguments = arguments.clone();
            if WINDOWS
                && let Some(first) = arguments.first_mut()
                && !first.is_empty()
                && !first.contains([':', '/', '\\'])
                && let Some(found) = crate::ExecutableFinder::new().find(first, None, &[])
            {
                *first = found;
            }
            arguments
                .iter()
                .map(|a| escape_argument(a))
                .collect::<Vec<_>>()
                .join(" ")
        }
    }
}

/// `replacePlaceholders($commandline, $env)`: `"${:NAME}"` becomes the
/// escaped value of `NAME`.
fn replace_placeholders(commandline: &str, env: &PhpArray) -> Result<String> {
    let mut result = String::with_capacity(commandline.len());
    let mut rest = commandline;
    while let Some(start) = rest.find("\"${:") {
        let after = &rest[start + 4..];
        let name_length = after
            .char_indices()
            .take_while(|(i, c)| {
                c.is_ascii_alphabetic() || *c == '_' || (*i > 0 && c.is_ascii_digit())
            })
            .count();
        if name_length == 0 || !after[name_length..].starts_with("}\"") {
            result.push_str(&rest[..=start]);
            rest = &rest[start + 1..];
            continue;
        }
        let name = &after[..name_length];
        result.push_str(&rest[..start]);
        match env.get(&Key::from(name)) {
            None | Some(Value::Bool(false)) => {
                return Err(Error::invalid_argument(format!(
                    "Command line is missing a value for parameter \"{name}\": {commandline}"
                )));
            }
            Some(value) => result.push_str(&escape_argument(&value_string(value))),
        }
        rest = &after[name_length + 2..];
    }
    result.push_str(rest);
    Ok(result)
}

/// Whether the array has the key: case ignored on Windows, as the
/// `strcasecmp` callbacks there do.
fn has_key(env: &PhpArray, key: &Key) -> bool {
    if WINDOWS {
        let wanted = env::key_bytes(key);
        env.keys()
            .any(|k| env::key_bytes(k).eq_ignore_ascii_case(&wanted))
    } else {
        env.contains_key(key)
    }
}

/// `getDefaultEnv()` for PHP's CLI: the variables of `getenv()` that
/// `$_SERVER` has too (all of them when none is), after `$_ENV`.
fn default_env() -> PhpArray {
    let all = env::getenv_all();
    let server = env::server_superglobal();
    let mut intersected = PhpArray::new();
    for (key, value) in all.iter() {
        if has_key(&server, key) {
            intersected.insert(key.clone(), value.clone());
        }
    }
    let base = if intersected.is_empty() {
        all
    } else {
        intersected
    };
    let superglobal = env::env_superglobal();
    let mut env = superglobal.clone();
    for (key, value) in base.iter() {
        if !has_key(&superglobal, key) {
            env.insert(key.clone(), value.clone());
        }
    }
    env
}

/// Where a [`ProcessIterator`] is in `getIterator()`'s loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Start,
    Condition,
    Out,
    Err,
    Empty,
    Next,
    Done,
}

/// The generator `Process::getIterator()` returns: `(type, data)` pairs,
/// lazily, as PHP's generator runs.
#[expect(
    clippy::struct_excessive_bools,
    reason = "getIterator()'s flags and locals"
)]
pub struct ProcessIterator {
    process: Process,
    clear_output: bool,
    blocking: bool,
    yield_out: bool,
    yield_err: bool,
    phase: Phase,
    out_found: bool,
    err_found: bool,
}

impl Iterator for ProcessIterator {
    type Item = Result<(&'static str, Vec<u8>)>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            match self.phase {
                Phase::Done => return None,
                Phase::Start => {
                    if let Err(error) = self
                        .process
                        .require_output_is_readable()
                        .and_then(|()| self.process.read_pipes_for_output("getIterator", false))
                    {
                        self.phase = Phase::Done;
                        return Some(Err(error));
                    }
                    self.phase = Phase::Condition;
                }
                Phase::Condition => {
                    let state = self.process.lock();
                    let more = state.callback_active
                        || (self.yield_out
                            && (!state.stdout.eof
                                || state.stdout.position > state.incremental_output_offset))
                        || (self.yield_err
                            && (!state.stderr.eof
                                || state.stderr.position > state.incremental_error_output_offset));
                    drop(state);
                    if !more {
                        self.phase = Phase::Done;
                        return None;
                    }
                    self.out_found = false;
                    self.err_found = false;
                    self.phase = Phase::Out;
                }
                Phase::Out => {
                    self.phase = Phase::Err;
                    if self.yield_out {
                        let mut state = self.process.lock();
                        let offset = state.incremental_output_offset;
                        let out = state.stdout.contents_from(offset);
                        if !out.is_empty() {
                            self.out_found = true;
                            if self.clear_output {
                                state.stdout.clear();
                                state.incremental_output_offset = 0;
                            } else {
                                state.incremental_output_offset = state.stdout.position;
                            }
                            return Some(Ok((OUT, out)));
                        }
                    }
                }
                Phase::Err => {
                    self.phase = Phase::Empty;
                    if self.yield_err {
                        let mut state = self.process.lock();
                        let offset = state.incremental_error_output_offset;
                        let err = state.stderr.contents_from(offset);
                        if !err.is_empty() {
                            self.err_found = true;
                            if self.clear_output {
                                state.stderr.clear();
                                state.incremental_error_output_offset = 0;
                            } else {
                                state.incremental_error_output_offset = state.stderr.position;
                            }
                            return Some(Ok((ERR, err)));
                        }
                    }
                }
                Phase::Empty => {
                    self.phase = Phase::Next;
                    if !self.blocking && !self.out_found && !self.err_found {
                        return Some(Ok((OUT, Vec::new())));
                    }
                }
                Phase::Next => {
                    let result = self.process.check_timeout().and_then(|()| {
                        self.process
                            .read_pipes_for_output("getIterator", self.blocking)
                    });
                    if let Err(error) = result {
                        self.phase = Phase::Done;
                        return Some(Err(error));
                    }
                    self.phase = Phase::Condition;
                }
            }
        }
    }
}
