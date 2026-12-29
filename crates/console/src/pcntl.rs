//! PHP's `pcntl` and `posix` functions that Console's signal handling
//! calls: `pcntl_signal()`, `pcntl_signal_get_handler()`,
//! `pcntl_async_signals()`, `pcntl_signal_dispatch()`, `pcntl_alarm()`,
//! `posix_getpid()` and `posix_kill()`, and the `SIG*` constants.
//!
//! A handler table stands in for the process's signal dispositions, and a
//! signal reaches it in one of these ways:
//! - `posix_kill(posix_getpid(), $signal)` delivers the signal to the
//!   table at once. With asynchronous signals on (what `SignalRegistry`
//!   turns on), PHP runs the handler before the next statement, so the
//!   result is the same; with them off, the signal waits for
//!   `pcntl_signal_dispatch()`, as in PHP.
//! - `pcntl_alarm($seconds)` sets a deadline. PHP runs the `SIGALRM`
//!   handler between two statements once the deadline is past; this port
//!   runs it at the next [`tick()`], which [`usleep()`], [`posix_kill()`]
//!   and [`pcntl_signal_dispatch()`] call.
//!
//! - A signal of the operating system (Ctrl+C in a terminal, `SIGTERM` of a
//!   supervisor) sets a flag, over `signal-hook`; its handler runs at the
//!   next [`tick()`] or [`pcntl_signal_dispatch()`]. PHP runs it before the
//!   next statement of any script. So that a command that never calls these
//!   functions still ends at Ctrl+C, the process listens to a signal from the
//!   first call after its handler was installed ([`system`]).
//!
//! A signal
//! whose disposition is `SIG_DFL` ends the process with `128 + $signal`
//! as its status (the shell's view of a process a signal ended), except
//! the signals whose default is to do nothing (`SIGCHLD`, `SIGCONT`,
//! `SIGURG`, `SIGWINCH`) or to stop the process (`SIGTSTP`, `SIGTTIN`,
//! `SIGTTOU`), which this port does not do.
//!
//! The table is per thread: a PHP process runs one script, and each Rust
//! test runs in its own thread.
//!
//! The constants are Linux's, and the errors PHP's, as
//! `tests/data/pcntl.json` records them (`scripts/record.sh
//! console-pcntl`, PHP 8.4 with pcntl built in).
//!
//! Upstream: none

use std::cell::RefCell;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::exception::{ConsoleError, Result};

mod system;

/// `SIG_IGN`.
pub const SIG_IGN: i64 = 1;
/// `SIG_DFL`.
pub const SIG_DFL: i64 = 0;
/// `SIG_ERR`.
pub const SIG_ERR: i64 = -1;
/// `SIGHUP`.
pub const SIGHUP: i64 = 1;
/// `SIGINT`.
pub const SIGINT: i64 = 2;
/// `SIGQUIT`.
pub const SIGQUIT: i64 = 3;
/// `SIGILL`.
pub const SIGILL: i64 = 4;
/// `SIGTRAP`.
pub const SIGTRAP: i64 = 5;
/// `SIGABRT`.
pub const SIGABRT: i64 = 6;
/// `SIGIOT`.
pub const SIGIOT: i64 = 6;
/// `SIGBUS`.
pub const SIGBUS: i64 = 7;
/// `SIGFPE`.
pub const SIGFPE: i64 = 8;
/// `SIGKILL`.
pub const SIGKILL: i64 = 9;
/// `SIGUSR1`.
pub const SIGUSR1: i64 = 10;
/// `SIGSEGV`.
pub const SIGSEGV: i64 = 11;
/// `SIGUSR2`.
pub const SIGUSR2: i64 = 12;
/// `SIGPIPE`.
pub const SIGPIPE: i64 = 13;
/// `SIGALRM`.
pub const SIGALRM: i64 = 14;
/// `SIGTERM`.
pub const SIGTERM: i64 = 15;
/// `SIGSTKFLT`.
pub const SIGSTKFLT: i64 = 16;
/// `SIGCLD`.
pub const SIGCLD: i64 = 17;
/// `SIGCHLD`.
pub const SIGCHLD: i64 = 17;
/// `SIGCONT`.
pub const SIGCONT: i64 = 18;
/// `SIGSTOP`.
pub const SIGSTOP: i64 = 19;
/// `SIGTSTP`.
pub const SIGTSTP: i64 = 20;
/// `SIGTTIN`.
pub const SIGTTIN: i64 = 21;
/// `SIGTTOU`.
pub const SIGTTOU: i64 = 22;
/// `SIGURG`.
pub const SIGURG: i64 = 23;
/// `SIGXCPU`.
pub const SIGXCPU: i64 = 24;
/// `SIGXFSZ`.
pub const SIGXFSZ: i64 = 25;
/// `SIGVTALRM`.
pub const SIGVTALRM: i64 = 26;
/// `SIGPROF`.
pub const SIGPROF: i64 = 27;
/// `SIGWINCH`.
pub const SIGWINCH: i64 = 28;
/// `SIGPOLL`.
pub const SIGPOLL: i64 = 29;
/// `SIGIO`.
pub const SIGIO: i64 = 29;
/// `SIGPWR`.
pub const SIGPWR: i64 = 30;
/// `SIGSYS`.
pub const SIGSYS: i64 = 31;
/// `SIGBABY`.
pub const SIGBABY: i64 = 31;
/// `SIGRTMIN`.
pub const SIGRTMIN: i64 = 34;
/// `SIGRTMAX`.
pub const SIGRTMAX: i64 = 64;
/// `SIG_BLOCK`.
pub const SIG_BLOCK: i64 = 0;
/// `SIG_UNBLOCK`.
pub const SIG_UNBLOCK: i64 = 1;
/// `SIG_SETMASK`.
pub const SIG_SETMASK: i64 = 2;

/// The `SIG*` constants in the order `(new
/// \ReflectionExtension('pcntl'))->getConstants()` lists them.
pub const CONSTANTS: [(&str, i64); 43] = [
    ("SIG_IGN", SIG_IGN),
    ("SIG_DFL", SIG_DFL),
    ("SIG_ERR", SIG_ERR),
    ("SIGHUP", SIGHUP),
    ("SIGINT", SIGINT),
    ("SIGQUIT", SIGQUIT),
    ("SIGILL", SIGILL),
    ("SIGTRAP", SIGTRAP),
    ("SIGABRT", SIGABRT),
    ("SIGIOT", SIGIOT),
    ("SIGBUS", SIGBUS),
    ("SIGFPE", SIGFPE),
    ("SIGKILL", SIGKILL),
    ("SIGUSR1", SIGUSR1),
    ("SIGSEGV", SIGSEGV),
    ("SIGUSR2", SIGUSR2),
    ("SIGPIPE", SIGPIPE),
    ("SIGALRM", SIGALRM),
    ("SIGTERM", SIGTERM),
    ("SIGSTKFLT", SIGSTKFLT),
    ("SIGCLD", SIGCLD),
    ("SIGCHLD", SIGCHLD),
    ("SIGCONT", SIGCONT),
    ("SIGSTOP", SIGSTOP),
    ("SIGTSTP", SIGTSTP),
    ("SIGTTIN", SIGTTIN),
    ("SIGTTOU", SIGTTOU),
    ("SIGURG", SIGURG),
    ("SIGXCPU", SIGXCPU),
    ("SIGXFSZ", SIGXFSZ),
    ("SIGVTALRM", SIGVTALRM),
    ("SIGPROF", SIGPROF),
    ("SIGWINCH", SIGWINCH),
    ("SIGPOLL", SIGPOLL),
    ("SIGIO", SIGIO),
    ("SIGPWR", SIGPWR),
    ("SIGSYS", SIGSYS),
    ("SIGBABY", SIGBABY),
    ("SIGRTMIN", SIGRTMIN),
    ("SIGRTMAX", SIGRTMAX),
    ("SIG_BLOCK", SIG_BLOCK),
    ("SIG_UNBLOCK", SIG_UNBLOCK),
    ("SIG_SETMASK", SIG_SETMASK),
];

/// The highest signal number.
const NSIG: i64 = 64;

/// The size of the disposition table (index 0 unused).
const TABLE_SIZE: usize = 65;

/// The signals no handler can be installed for: `SIGKILL`, `SIGSTOP`,
/// and the two the C library keeps for itself.
const UNCATCHABLE: [i64; 4] = [SIGKILL, SIGSTOP, 32, 33];

/// A PHP callable installed as a signal handler: called with the
/// signal's number.
pub type SignalCallback = Arc<dyn Fn(i64) -> Result<()> + Send + Sync>;

/// What `pcntl_signal()` takes and `pcntl_signal_get_handler()` gives:
/// `SIG_DFL`, `SIG_IGN` or a callable.
#[derive(Clone)]
pub enum SignalDisposition {
    /// `SIG_DFL`.
    Default,
    /// `SIG_IGN`.
    Ignore,
    /// A callable.
    Handler(SignalCallback),
}

impl SignalDisposition {
    /// A handler from a closure.
    pub fn handler(f: impl Fn(i64) -> Result<()> + Send + Sync + 'static) -> Self {
        Self::Handler(Arc::new(f))
    }

    /// `is_callable($handler)`: the callable, if it is one.
    pub fn callback(&self) -> Option<&SignalCallback> {
        match self {
            Self::Handler(callback) => Some(callback),
            Self::Default | Self::Ignore => None,
        }
    }
}

/// `==`: the same constant, or the same callable.
impl PartialEq for SignalDisposition {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Default, Self::Default) | (Self::Ignore, Self::Ignore) => true,
            (Self::Handler(a), Self::Handler(b)) => same_callback(a, b),
            _ => false,
        }
    }
}

impl std::fmt::Debug for SignalDisposition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Default => f.write_str("SIG_DFL"),
            Self::Ignore => f.write_str("SIG_IGN"),
            Self::Handler(callback) => write!(f, "Handler({:p})", Arc::as_ptr(callback)),
        }
    }
}

/// Whether two callables are the same object (`===`).
pub fn same_callback(a: &SignalCallback, b: &SignalCallback) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b))
}

/// The process's signal state, as this port keeps it.
struct State {
    /// The disposition of signals 1 to 64, `SIG_DFL` where unset.
    dispositions: Vec<SignalDisposition>,
    /// `pcntl_async_signals()`.
    async_signals: bool,
    /// Signals received while asynchronous signals were off.
    pending: Vec<i64>,
    /// When `SIGALRM` is due.
    alarm: Option<Instant>,
}

impl State {
    fn new() -> Self {
        Self {
            dispositions: vec![SignalDisposition::Default; TABLE_SIZE],
            async_signals: false,
            pending: Vec::new(),
            alarm: None,
        }
    }
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::new());
}

/// The index of `signal` in the table, if it is a signal number.
fn index(signal: i64) -> Option<usize> {
    if (1..=NSIG).contains(&signal) {
        usize::try_from(signal).ok()
    } else {
        None
    }
}

/// `new \ValueError($message)`.
fn value_error(message: String) -> ConsoleError {
    ConsoleError::Other {
        class: "ValueError".to_owned(),
        message,
    }
}

/// PHP's fatal error for a signal without a handler.
fn not_installed(signal: i64) -> ConsoleError {
    ConsoleError::Other {
        class: "Error".to_owned(),
        message: format!("Error installing signal handler for {signal}"),
    }
}

/// `pcntl_signal($signal, $handler)`: installs `handler` for `signal`.
///
/// # Errors
///
/// `ValueError` for a number that is not a signal. For a signal no
/// handler can be installed for, PHP ends the script with a fatal error
/// ("Error installing signal handler for 9"); this is an `Error` with
/// that message.
pub fn pcntl_signal(signal: i64, handler: SignalDisposition) -> Result<bool> {
    if signal < 1 {
        return Err(value_error(
            "pcntl_signal(): Argument #1 ($signal) must be greater than or equal to 1".to_owned(),
        ));
    }
    let Some(index) = index(signal) else {
        return Err(value_error(format!(
            "pcntl_signal(): Argument #1 ($signal) must be less than {}",
            NSIG + 1
        )));
    };
    if UNCATCHABLE.contains(&signal) {
        return Err(not_installed(signal));
    }
    system::follow(signal, &handler, false).map_err(|_| not_installed(signal))?;
    STATE.with(|state| state.borrow_mut().dispositions[index] = handler);
    Ok(true)
}

/// `pcntl_signal_get_handler($signal)`.
///
/// # Errors
///
/// `ValueError` for a number that is not a signal.
pub fn pcntl_signal_get_handler(signal: i64) -> Result<SignalDisposition> {
    let Some(index) = index(signal) else {
        return Err(value_error(format!(
            "pcntl_signal_get_handler(): Argument #1 ($signal) must be between 1 and {NSIG}"
        )));
    };
    Ok(STATE.with(|state| state.borrow().dispositions[index].clone()))
}

/// `pcntl_async_signals($enable)`: whether asynchronous signals were on;
/// `Some` turns them on or off.
pub fn pcntl_async_signals(enable: Option<bool>) -> bool {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let previous = state.async_signals;
        if let Some(enable) = enable {
            state.async_signals = enable;
        }
        previous
    })
}

/// `pcntl_alarm($seconds)`: `SIGALRM` in `seconds` seconds (0 cancels
/// the alarm); the seconds the previous alarm had left, 0 if none.
pub fn pcntl_alarm(seconds: i64) -> i64 {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let now = Instant::now();
        let remaining = state.alarm.map_or(0, |due| {
            let left = due.saturating_duration_since(now);
            // alarm() rounds up what is left
            let whole = left.as_secs() + u64::from(left.subsec_nanos() > 0);
            i64::try_from(whole).unwrap_or(i64::MAX)
        });
        state.alarm = u64::try_from(seconds)
            .ok()
            .filter(|&s| s > 0)
            .map(|s| now + Duration::from_secs(s));
        remaining
    })
}

/// `posix_getpid()`.
pub fn posix_getpid() -> i64 {
    i64::from(std::process::id())
}

/// `posix_kill($pid, $signal)`: sends `signal` to this process. Another
/// process cannot be reached from here: that gives `false`, as for a
/// process that does not exist; so does a number that is not a signal.
/// Signal 0 only checks that the process exists.
///
/// # Errors
///
/// What the handler throws.
pub fn posix_kill(pid: i64, signal: i64) -> Result<bool> {
    if pid != posix_getpid() {
        return Ok(false);
    }
    if signal == 0 {
        return Ok(true);
    }
    if index(signal).is_none() {
        return Ok(false);
    }
    raise(signal)?;
    tick()?;
    Ok(true)
}

/// `pcntl_signal_dispatch()`: runs the handlers of the signals received
/// while asynchronous signals were off.
///
/// # Errors
///
/// What a handler throws.
pub fn pcntl_signal_dispatch() -> Result<bool> {
    due_alarm()?;
    system_signals()?;
    let pending = STATE.with(|state| std::mem::take(&mut state.borrow_mut().pending));
    for signal in pending {
        run_handler(signal)?;
    }
    Ok(true)
}

/// `usleep($microseconds)`, then [`tick()`]. A signal ends the sleep, as in
/// PHP.
///
/// # Errors
///
/// What a handler throws.
pub fn usleep(microseconds: u64) -> Result<()> {
    /// The time between two looks at the signals.
    const STEP: Duration = Duration::from_millis(10);

    let end = Instant::now() + Duration::from_micros(microseconds);
    loop {
        system_signals()?;
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() || STATE.with(|state| !state.borrow().pending.is_empty()) {
            return tick();
        }
        std::thread::sleep(left.min(STEP));
    }
}

/// What PHP does between two statements: an alarm that is due raises
/// `SIGALRM`, and with asynchronous signals on, pending signals run
/// their handlers.
///
/// # Errors
///
/// What a handler throws.
pub fn tick() -> Result<()> {
    due_alarm()?;
    system_signals()?;
    if STATE.with(|state| state.borrow().async_signals) {
        pcntl_signal_dispatch()?;
    }
    Ok(())
}

/// Listens to the signals that have a disposition in this thread, and
/// raises those that the operating system gave.
fn system_signals() -> Result<()> {
    let set: Vec<(i64, SignalDisposition)> = STATE.with(|state| {
        let state = state.borrow();
        let table = (0..).zip(&state.dispositions);
        table
            .filter(|(_, disposition)| **disposition != SignalDisposition::Default)
            .map(|(signal, disposition)| (signal, disposition.clone()))
            .collect()
    });
    for (signal, disposition) in set {
        system::follow(signal, &disposition, true).map_err(|_| not_installed(signal))?;
        if system::take(signal) {
            raise(signal)?;
        }
    }
    Ok(())
}

/// Raises `SIGALRM` if the alarm is due.
fn due_alarm() -> Result<()> {
    let due = STATE.with(|state| {
        let mut state = state.borrow_mut();
        match state.alarm {
            Some(at) if at <= Instant::now() => {
                state.alarm = None;
                true
            }
            _ => false,
        }
    });
    if due { raise(SIGALRM) } else { Ok(()) }
}

/// The signal reaches the process: the default action, nothing, or the
/// handler (now, or once dispatched).
fn raise(signal: i64) -> Result<()> {
    let disposition = pcntl_signal_get_handler(signal)?;
    match disposition {
        SignalDisposition::Ignore => Ok(()),
        SignalDisposition::Default => {
            default_action(signal);
            Ok(())
        }
        SignalDisposition::Handler(_) => {
            STATE.with(|state| state.borrow_mut().pending.push(signal));
            Ok(())
        }
    }
}

/// Calls the handler installed for `signal` now (the disposition may
/// have changed since the signal arrived: PHP calls the current one).
fn run_handler(signal: i64) -> Result<()> {
    match pcntl_signal_get_handler(signal)? {
        SignalDisposition::Handler(callback) => callback(signal),
        SignalDisposition::Ignore => Ok(()),
        SignalDisposition::Default => {
            default_action(signal);
            Ok(())
        }
    }
}

/// `SIG_DFL`: ends the process, unless the signal's default is to do
/// nothing or to stop it.
fn default_action(signal: i64) {
    if [
        SIGCHLD, SIGCONT, SIGURG, SIGWINCH, SIGTSTP, SIGTTIN, SIGTTOU,
    ]
    .contains(&signal)
    {
        return;
    }
    let status = i32::try_from(128 + signal).unwrap_or(1);
    std::process::exit(status);
}
