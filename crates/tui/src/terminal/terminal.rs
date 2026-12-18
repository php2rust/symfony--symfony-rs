//! `Symfony\Component\Tui\Terminal\Terminal`: the real terminal, on the
//! process's standard input and output.
//!
//! Upstream runs on revolt/event-loop; so does this port, through
//! `revolt-event-loop`. `shell_exec('stty ...')` runs `stty` through
//! `/bin/sh` with the process's own standard input, as PHP's `popen()`
//! does, so that it reaches the terminal. Standard input and output are
//! read and written with single system calls (rustix), as PHP's `fread()`
//! and `fwrite()` on its unbuffered `STDIN` and `STDOUT` do.
//!
//! Upstream: symfony/tui Terminal/Terminal.php

#![expect(
    clippy::disallowed_types,
    reason = "the terminal's state is shared with the callbacks it registers on the event loop, as the PHP closures share $this"
)]

use std::cell::{Cell, RefCell};
use std::fmt;
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::rc::{Rc, Weak};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use revolt_event_loop::EventLoop;
use rustix::event::{PollFd, PollFlags, Timespec};
use rustix::io::Errno;

use super::env;
use super::terminal_interface::{Callback, InputCallback, TerminalInterface};
use crate::input::StdinBuffer;
use crate::php::trim;

/// How long an incomplete escape sequence waits for the rest of its bytes, in seconds.
const PENDING_INPUT_TIMEOUT: f64 = 0.05;
/// How long the start of a sequence that is no key waits for its end after that, before it is dropped, in seconds.
const SPLIT_SEQUENCE_TIMEOUT: f64 = 1.0;
/// How long a lone ESC waits for the rest of an escape sequence, locally and over SSH, in seconds.
const ESCAPE_TIMEOUT: f64 = 0.01;
const SSH_ESCAPE_TIMEOUT: f64 = 0.1;
/// How long `stop()` waits for the reply that ends the input still on its way, in seconds.
const DISCARD_INPUT_TIMEOUT: u64 = 1;
/// How often the timer that keeps the event loop alive without STDIN fires, in seconds.
const KEEP_ALIVE_INTERVAL: f64 = 60.0;

/// `Terminal`.
pub struct Terminal {
    inner: Rc<Inner>,
}

/// The terminal's state, shared with its event loop callbacks.
#[derive(Default)]
struct Inner {
    stdin_buffer: RefCell<Option<StdinBuffer>>,
    initial_stty_state: RefCell<Vec<u8>>,
    kitty_protocol_active: Cell<bool>,
    started: Cell<bool>,
    /// Counts the calls of `start()` and `stop()`: a callback that ran one
    /// of them must not get its old buffer or callback back. Rust only.
    generation: Cell<u64>,
    stdin_callback_id: RefCell<Option<String>>,
    signal_callback_id: RefCell<Option<String>>,
    pending_input_timer_id: RefCell<Option<String>>,
    keep_alive_timer_id: RefCell<Option<String>>,
    on_input: RefCell<Option<InputCallback>>,
    on_resize: RefCell<Option<Callback>>,
    on_kitty_protocol_activated: RefCell<Option<Callback>>,
    // Cached terminal dimensions (refreshed on SIGWINCH)
    cached_columns: Cell<Option<i64>>,
    cached_rows: Cell<Option<i64>>,
}

impl fmt::Debug for Terminal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Terminal")
            .field("started", &self.inner.started.get())
            .field(
                "kitty_protocol_active",
                &self.inner.kitty_protocol_active.get(),
            )
            .field("cached_columns", &self.inner.cached_columns.get())
            .field("cached_rows", &self.inner.cached_rows.get())
            .finish_non_exhaustive()
    }
}

impl Default for Terminal {
    fn default() -> Self {
        Self::new()
    }
}

impl Terminal {
    /// `new Terminal()`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: Rc::new(Inner::default()),
        }
    }

    // Rust only: what upstream's tests reach through reflection.

    /// Sets the private `$cachedColumns`.
    pub fn set_cached_columns(&self, columns: Option<i64>) {
        self.inner.cached_columns.set(columns);
    }

    /// Sets the private `$cachedRows`.
    pub fn set_cached_rows(&self, rows: Option<i64>) {
        self.inner.cached_rows.set(rows);
    }

    /// The private `getEscapeTimeout()`: how long a lone ESC waits for the
    /// rest of an escape sequence before it is the Escape key, in seconds.
    ///
    /// Legacy Alt+key input is ESC followed by the key, so a high-latency
    /// connection needs a longer window to reassemble it.
    #[must_use]
    #[expect(
        clippy::unused_self,
        reason = "an instance method upstream, which its tests call on a terminal"
    )]
    pub fn get_escape_timeout(&self) -> f64 {
        escape_timeout()
    }

    /// The private `fireAndForget()`: starts a command in the background.
    ///
    /// The command is backgrounded via the shell so that waiting for the
    /// shell returns immediately without waiting for the command to
    /// finish, and without leaking process resources or accumulating
    /// zombies.
    #[expect(
        clippy::unused_self,
        reason = "an instance method upstream, which its tests call on a terminal"
    )]
    pub fn fire_and_forget(&self, command: &[&str]) {
        fire_and_forget(command);
    }

    /// Sets the private `$onInput` and `$started`, then calls the private
    /// `setupStdinBuffer()`, as upstream's tests do to feed input to
    /// `processInput()` without a terminal.
    pub fn start_input_processing(&self, on_input: InputCallback) {
        *self.inner.on_input.borrow_mut() = Some(on_input);
        self.inner.started.set(true);
        self.inner.setup_stdin_buffer();
    }

    /// The private `processInput()`.
    pub fn process_input(&self, data: &[u8]) {
        self.inner.process_input(data);
    }
}

impl TerminalInterface for Terminal {
    fn start(
        &mut self,
        on_input: InputCallback,
        on_resize: Callback,
        on_kitty_protocol_activated: Callback,
    ) {
        let inner = &self.inner;
        if inner.started.get() {
            return;
        }

        *inner.on_input.borrow_mut() = Some(on_input);
        *inner.on_resize.borrow_mut() = Some(on_resize);
        *inner.on_kitty_protocol_activated.borrow_mut() = Some(on_kitty_protocol_activated);
        inner.started.set(true);
        inner.generation.set(inner.generation.get().wrapping_add(1));

        // SIGWINCH was not watched until now, so the size may have changed since it was read
        inner.cached_columns.set(None);
        inner.cached_rows.set(None);

        // Save initial terminal state and enable raw mode
        if has_stty_available() {
            *inner.initial_stty_state.borrow_mut() = shell_exec("stty -g").unwrap_or_default();

            // Enable raw mode, equivalent to cfmakeraw(), matching Node.js
            // setRawMode(true) used by the Pi reference implementation.
            // This disables canonical mode, echo, signal interpretation, and
            // extended input processing so that ALL key combinations (including
            // Ctrl+C, Ctrl+Z, Alt+Backspace) are delivered as raw bytes to the
            // application rather than being intercepted by the kernel.
            shell_exec("stty raw -echo");
        }

        // Set up stdin buffer for proper sequence parsing - must be done
        // BEFORE sending any queries so responses can be captured
        inner.setup_stdin_buffer();

        // Enable bracketed paste mode
        write(b"\x1b[?2004h");

        // Set up signal handlers for resize using Revolt's event loop
        let this = Rc::clone(inner);
        let signal_callback_id =
            EventLoop::on_signal(rustix::process::Signal::WINCH.as_raw(), move |_, _| {
                // Clear cached dimensions so they get re-read
                this.cached_columns.set(None);
                this.cached_rows.set(None);

                this.call(&this.on_resize, |on_resize| on_resize());
                Ok(())
            });
        *inner.signal_callback_id.borrow_mut() = signal_callback_id.ok();

        // Query for Kitty keyboard protocol support
        // If terminal supports it, it will respond with \x1b[?<flags>u
        // which is handled in setupStdinBuffer()
        write(b"\x1b[?u");

        // Register STDIN watcher with Revolt's event loop for non-blocking input
        let this = Rc::clone(inner);
        let stdin_callback_id = EventLoop::on_readable(io::stdin(), move |_, stdin| {
            let mut data = [0; 4096];
            match rustix::io::read(stdin, &mut data) {
                Ok(length) if length > 0 => this.process_input(&data[..length]),
                // An empty read without EOF only means that no data is ready yet.
                Err(Errno::AGAIN | Errno::INTR) => {}
                _ => {
                    // A stream at EOF stays readable, so watching it would run this callback on every turn of the loop.
                    this.stop_reading_stdin();

                    // Keep the event loop alive. Without pcntl, nothing else may be left to wait for and the loop would end.
                    // With pcntl, a loop that only waits for a signal can fail on PHP 8.6, as usleep() rejects an endless sleep there.
                    *this.keep_alive_timer_id.borrow_mut() =
                        EventLoop::repeat(KEEP_ALIVE_INTERVAL, |_| Ok(())).ok();
                }
            }
            Ok(())
        });
        *inner.stdin_callback_id.borrow_mut() = Some(stdin_callback_id);
    }

    fn stop(&mut self) {
        let inner = &self.inner;
        if !inner.started.get() {
            return;
        }
        inner.started.set(false);
        inner.generation.set(inner.generation.get().wrapping_add(1));

        // Cancel STDIN watcher and the timer that kept the loop alive without it
        inner.stop_reading_stdin();

        if let Some(callback_id) = inner.keep_alive_timer_id.take() {
            EventLoop::cancel(&callback_id);
        }

        if let Some(callback_id) = inner.pending_input_timer_id.take() {
            EventLoop::cancel(&callback_id);
        }

        // Cancel signal watcher
        if let Some(callback_id) = inner.signal_callback_id.take() {
            EventLoop::cancel(&callback_id);
        }

        // Disable bracketed paste mode
        write(b"\x1b[?2004l");

        // Disable Kitty keyboard protocol if we enabled it
        if inner.kitty_protocol_active.get() {
            write(b"\x1b[<u");
            inner.kitty_protocol_active.set(false);
            discard_pending_input();
        }

        // Clear stdin buffer
        if let Some(mut stdin_buffer) = inner.stdin_buffer.take() {
            stdin_buffer.clear();
        }

        // Restore terminal state
        let initial_stty_state = inner.initial_stty_state.borrow().clone();
        if !initial_stty_state.is_empty() {
            let state = String::from_utf8_lossy(trim(&initial_stty_state)).into_owned();
            shell_exec(&format!("stty {}", escapeshellarg(&state)));
        }

        let callbacks = (
            inner.on_input.take(),
            inner.on_resize.take(),
            inner.on_kitty_protocol_activated.take(),
        );
        drop(callbacks);
    }

    fn write(&mut self, data: &[u8]) {
        write(data);
    }

    fn get_columns(&self) -> i64 {
        if self.inner.cached_columns.get().is_none() {
            self.inner.refresh_dimensions();
        }

        match self.inner.cached_columns.get() {
            Some(columns) if columns != 0 => columns,
            _ => get_size_from_env("COLUMNS").unwrap_or(80),
        }
    }

    fn get_rows(&self) -> i64 {
        if self.inner.cached_rows.get().is_none() {
            self.inner.refresh_dimensions();
        }

        match self.inner.cached_rows.get() {
            Some(rows) if rows != 0 => rows,
            _ => get_size_from_env("LINES").unwrap_or(24),
        }
    }

    fn is_kitty_protocol_active(&self) -> bool {
        self.inner.kitty_protocol_active.get()
    }

    fn move_by(&mut self, lines: i64) {
        if lines > 0 {
            write(format!("\x1b[{lines}B").as_bytes());
        } else if lines < 0 {
            write(format!("\x1b[{}A", -lines).as_bytes());
        }
    }

    fn hide_cursor(&mut self) {
        write(b"\x1b[?25l");
    }

    fn show_cursor(&mut self) {
        write(b"\x1b[?25h");
    }

    fn clear_line(&mut self) {
        write(b"\x1b[2K");
    }

    fn clear_from_cursor(&mut self) {
        write(b"\x1b[0J");
    }

    fn clear_screen(&mut self) {
        write(b"\x1b[2J\x1b[H");
    }

    fn set_title(&mut self, title: &[u8]) {
        // preg_replace("/[\x00-\x1f\x7f]|\xc2[\x80-\x9f]/", '', $title)
        let mut safe = Vec::with_capacity(title.len());
        let mut i = 0;
        while i < title.len() {
            match title[i] {
                0x00..=0x1f | 0x7f => i += 1,
                0xc2 if matches!(title.get(i + 1), Some(0x80..=0x9f)) => i += 2,
                byte => {
                    safe.push(byte);
                    i += 1;
                }
            }
        }

        let mut sequence = b"\x1b]0;".to_vec();
        sequence.extend_from_slice(&safe);
        sequence.push(0x07);
        write(&sequence);
    }

    fn bell(&mut self) {
        if cfg!(target_os = "macos") && Path::new("/System/Library/Sounds/Glass.aiff").exists() {
            // On macOS, play the system sound in the background to avoid
            // blocking the event loop.
            fire_and_forget(&["afplay", "/System/Library/Sounds/Glass.aiff"]);

            return;
        }

        write(b"\x07");
    }

    fn is_virtual(&self) -> bool {
        false
    }
}

impl Inner {
    /// Calls the callback in `slot`, out of its cell so that it can stop or
    /// restart the terminal, and puts it back unless it did.
    fn call<C: ?Sized>(&self, slot: &RefCell<Option<Box<C>>>, call: impl FnOnce(&mut C)) {
        let Some(mut callback) = slot.take() else {
            return;
        };
        let generation = self.generation.get();

        call(&mut callback);

        if self.generation.get() == generation {
            let mut slot = slot.borrow_mut();
            if slot.is_none() {
                *slot = Some(callback);
            }
        }
    }

    /// Runs `f` on the stdin buffer, out of its cell so that the callbacks
    /// it calls can stop or restart the terminal; the buffer goes back
    /// unless they did, as upstream's `stop()` clears and drops it.
    fn with_stdin_buffer(&self, f: impl FnOnce(&mut StdinBuffer)) {
        let Some(mut stdin_buffer) = self.stdin_buffer.take() else {
            return;
        };
        let generation = self.generation.get();

        f(&mut stdin_buffer);

        if self.generation.get() == generation {
            *self.stdin_buffer.borrow_mut() = Some(stdin_buffer);
        }
    }

    /// The bytes the stdin buffer holds, `None` without a buffer.
    fn pending_input(&self) -> Option<Vec<u8>> {
        self.stdin_buffer
            .borrow()
            .as_ref()
            .map(|stdin_buffer| stdin_buffer.get_buffer().to_vec())
    }

    /// Refresh terminal dimensions from stty.
    fn refresh_dimensions(&self) {
        // Query terminal size directly using stty
        // shell_exec is required here because stty must operate on the
        // process's own tty; proc_open gives the child a pipe, not the tty.
        let stty_output = if has_stty_available() {
            shell_exec("stty size 2>/dev/null")
        } else {
            None
        };

        if let Some((rows, columns)) = stty_output
            .as_deref()
            .and_then(|output| parse_size(trim(output)))
        {
            self.cached_rows.set(Some(rows));
            self.cached_columns.set(Some(columns));
        } else {
            // Unknown without a terminal on stdin, like the "0 0" of a pseudo-terminal whose size was never set
            self.cached_columns.set(Some(0));
            self.cached_rows.set(Some(0));
        }
    }

    /// Set up `StdinBuffer` to split batched input into individual sequences.
    fn setup_stdin_buffer(self: &Rc<Self>) {
        let mut stdin_buffer = StdinBuffer::new();
        let generation = self.generation.get();

        // Forward individual sequences to the input handler
        let this = Rc::downgrade(self);
        stdin_buffer.on_data(move |sequence| {
            let Some(this) = current(&this, generation) else {
                return;
            };

            // Check for Kitty protocol response (only if not already enabled)
            if !this.kitty_protocol_active.get() && is_kitty_response(sequence) {
                this.kitty_protocol_active.set(true);
                // Enable Kitty keyboard protocol with enhanced features
                // Flag 1 = disambiguate escape codes
                // Flag 2 = report event types (press/repeat/release)
                // Flag 4 = report alternate keys
                write(b"\x1b[>7u");

                // Notify the TUI that Kitty protocol is active
                this.call(&this.on_kitty_protocol_activated, |on_kitty| on_kitty());

                return; // Don't forward protocol response to TUI
            }

            this.call(&this.on_input, |on_input| on_input(sequence));
        });

        // Re-wrap paste content with bracketed paste markers
        let this = Rc::downgrade(self);
        stdin_buffer.on_paste(move |content| {
            let Some(this) = current(&this, generation) else {
                return;
            };

            let mut data = b"\x1b[200~".to_vec();
            data.extend_from_slice(content);
            data.extend_from_slice(b"\x1b[201~");
            this.call(&this.on_input, |on_input| on_input(&data));
        });

        *self.stdin_buffer.borrow_mut() = Some(stdin_buffer);
    }

    fn stop_reading_stdin(&self) {
        if let Some(callback_id) = self.stdin_callback_id.take() {
            EventLoop::cancel(&callback_id);
        }
    }

    fn process_input(self: &Rc<Self>, data: &[u8]) {
        if let Some(callback_id) = self.pending_input_timer_id.take() {
            EventLoop::cancel(&callback_id);
        }

        if self.stdin_buffer.borrow().is_none() {
            return;
        }

        self.with_stdin_buffer(|stdin_buffer| stdin_buffer.process(data));

        // An InputEvent listener may call stop() during process()
        if !self.started.get() {
            return;
        }

        // Give up on a pending escape sequence when the rest of it does not arrive in time, so that input is not held back behind a sequence that never completes.
        // A lone ESC is the Escape key unless the rest of a sequence follows: a read can end right after it, over SSH in particular, so it waits too.
        let pending = self.pending_input().unwrap_or_default();
        if !pending.is_empty() {
            let timeout = if pending == b"\x1b" {
                escape_timeout()
            } else {
                PENDING_INPUT_TIMEOUT
            };
            let this = Rc::clone(self);
            *self.pending_input_timer_id.borrow_mut() = EventLoop::delay(timeout, move |_| {
                this.flush_pending_input();
                Ok(())
            })
            .ok();
        }
    }

    /// The timer of `processInput()` that gives up on a pending sequence.
    fn flush_pending_input(self: &Rc<Self>) {
        self.pending_input_timer_id.take();
        self.with_stdin_buffer(StdinBuffer::flush_pending);

        // An InputEvent listener may call stop()
        if self.started.get()
            && self
                .pending_input()
                .is_none_or(|pending| !pending.is_empty())
        {
            let this = Rc::clone(self);
            *self.pending_input_timer_id.borrow_mut() =
                EventLoop::delay(SPLIT_SEQUENCE_TIMEOUT, move |_| {
                    this.pending_input_timer_id.take();
                    if let Some(stdin_buffer) = this.stdin_buffer.borrow_mut().as_mut() {
                        stdin_buffer.drop_pending();
                    }
                    Ok(())
                })
                .ok();
        }
    }
}

/// The terminal a stdin buffer callback belongs to, unless it was dropped,
/// or stopped or restarted since the buffer was set up (upstream's `stop()`
/// clears the buffer, so nothing more comes out of it).
fn current(this: &Weak<Inner>, generation: u64) -> Option<Rc<Inner>> {
    this.upgrade()
        .filter(|this| this.generation.get() == generation)
}

/// `preg_match('/^\x1b\[\?(\d+)u$/', $sequence)`.
fn is_kitty_response(sequence: &[u8]) -> bool {
    let sequence = sequence.strip_suffix(b"\n").unwrap_or(sequence);
    sequence
        .strip_prefix(b"\x1b[?")
        .and_then(|rest| rest.strip_suffix(b"u"))
        .is_some_and(|flags| !flags.is_empty() && flags.iter().all(u8::is_ascii_digit))
}

/// `preg_match('/\x1b\[\?\d+u$/D', $input)`.
fn ends_with_kitty_reply(input: &[u8]) -> bool {
    let Some(rest) = input.strip_suffix(b"u") else {
        return false;
    };
    let digits = rest
        .iter()
        .rev()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    digits > 0 && rest[..rest.len() - digits].ends_with(b"\x1b[?")
}

/// `fwrite(\STDOUT, $data)` until all of it is written.
fn write(data: &[u8]) {
    let stdout = io::stdout();
    // What went through std's own buffer comes first; PHP's STDOUT has none.
    let _ = stdout.lock().flush();

    // STDOUT is non-blocking when the event loop driver made STDIN non-blocking, as they usually share the same file description.
    // The write is finished synchronously, so that a frame is never partially drawn.
    let mut data = data;
    while !data.is_empty() {
        let written = match rustix::io::write(&stdout, data) {
            Ok(written) => written,
            Err(Errno::AGAIN | Errno::INTR) => 0,
            Err(_) => return,
        };

        data = &data[written..];

        if !data.is_empty() {
            let mut fds = [PollFd::new(&stdout, PollFlags::OUT)];
            let _ = rustix::event::poll(&mut fds, None);
        }
    }
}

/// Discard the input sent before the terminal stopped using the Kitty protocol.
///
/// Over a slow connection, the release of the key that quits is still on its way, and the shell would read it as text.
/// The terminal replies to the query after everything it sent before, so the reply tells when to stop reading.
fn discard_pending_input() {
    write(b"\x1b[?u");

    // Read byte by byte and unbuffered, as what follows the reply is for the shell
    let stdin = io::stdin();
    let mut input: Vec<u8> = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(DISCARD_INPUT_TIMEOUT);

    while !ends_with_kitty_reply(&input) {
        let timeout = deadline.saturating_duration_since(Instant::now());
        if timeout.as_micros() == 0 {
            return;
        }

        let timeout = Timespec {
            tv_sec: i64::try_from(timeout.as_secs()).unwrap_or(i64::MAX),
            tv_nsec: i64::from(timeout.subsec_micros()) * 1000,
        };
        let mut fds = [PollFd::new(&stdin, PollFlags::IN)];
        // Interrupted by a signal, or nothing came yet
        if !matches!(rustix::event::poll(&mut fds, Some(&timeout)), Ok(ready) if ready > 0) {
            continue;
        }

        let mut data = [0; 1];
        match rustix::io::read(&stdin, &mut data) {
            Ok(1) => {}
            Err(Errno::AGAIN | Errno::INTR) => continue,
            _ => return,
        }

        // The reply is much shorter than that
        let keep = input.len().saturating_sub(16);
        input.drain(..keep);
        input.push(data[0]);
    }
}

/// `shell_exec($command)`: the command's standard output, `None` when it
/// printed nothing or could not run (PHP's `null` and `false`). Standard
/// input and error are the process's own, as with PHP's `popen()`.
fn shell_exec(command: &str) -> Option<Vec<u8>> {
    let output = Command::new("/bin/sh")
        .arg("-c")
        .arg(command)
        .stdin(Stdio::inherit())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .output()
        .ok()?;

    (!output.stdout.is_empty()).then_some(output.stdout)
}

/// `escapeshellarg($argument)`.
fn escapeshellarg(argument: &str) -> String {
    format!("'{}'", argument.replace('\'', "'\\''"))
}

/// Start a command in the background (fire-and-forget).
///
/// The command is backgrounded via the shell so that waiting for the shell
/// returns immediately without waiting for the command to finish, and
/// without leaking process resources or accumulating zombies.
fn fire_and_forget(command: &[&str]) {
    let command = command
        .iter()
        .map(|argument| escapeshellarg(argument))
        .collect::<Vec<_>>()
        .join(" ");
    let process = Command::new("/bin/sh")
        .arg("-c")
        .arg(format!("{command} >/dev/null 2>&1 &"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();

    if let Ok(mut process) = process {
        drop(process.stdin.take());
        drop(process.stdout.take());
        drop(process.stderr.take());
        let _ = process.wait();
    }
}

/// Check if stty is available on this system.
fn has_stty_available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();

    *AVAILABLE.get_or_init(|| {
        if cfg!(windows) {
            return false;
        }

        // (bool) shell_exec('stty 2>/dev/null')
        shell_exec("stty 2>/dev/null").is_some_and(|output| output != b"0")
    })
}

/// `preg_match('/^(\d+)\s+(\d+)$/', $output, $matches)`: rows and columns.
fn parse_size(output: &[u8]) -> Option<(i64, i64)> {
    let output = output.strip_suffix(b"\n").unwrap_or(output);
    let rows_end = output.iter().position(|byte| !byte.is_ascii_digit())?;
    let (rows, rest) = output.split_at(rows_end);
    let space_end = rest
        .iter()
        .position(|byte| !matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c))?;
    let (space, columns) = rest.split_at(space_end);

    if rows.is_empty()
        || space.is_empty()
        || columns.is_empty()
        || !columns.iter().all(u8::is_ascii_digit)
    {
        return None;
    }

    Some((php_int(rows), php_int(columns)))
}

/// `(int) $digits`: saturates as PHP does.
fn php_int(digits: &[u8]) -> i64 {
    std::str::from_utf8(digits)
        .ok()
        .and_then(|digits| digits.parse().ok())
        .unwrap_or(i64::MAX)
}

/// How long a lone ESC waits for the rest of an escape sequence before it
/// is the Escape key, in seconds.
fn escape_timeout() -> f64 {
    if env::getenv("SSH_CONNECTION").is_some() || env::getenv("SSH_TTY").is_some() {
        SSH_ESCAPE_TIMEOUT
    } else {
        ESCAPE_TIMEOUT
    }
}

fn get_size_from_env(name: &str) -> Option<i64> {
    let size = env::getenv(name)?;

    (!size.is_empty() && size.iter().all(u8::is_ascii_digit))
        .then(|| php_int(&size))
        .filter(|&size| 0 < size)
}
