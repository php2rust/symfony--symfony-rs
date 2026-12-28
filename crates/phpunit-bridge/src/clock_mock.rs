//! `ClockMock`: the clock functions of a `time-sensitive` test, on a
//! mocked clock.
//!
//! The mocked clock is the workspace's shared one, [`php2rs_compatibility_tools::value::clock`]:
//! every port that reads `php2rs_compatibility_tools::value::clock::time()` or `microtime()` sees
//! the time this module sets, for the current thread.
//!
//! PHP's `ClockMock::register($class)` declares `time()`, `microtime()`,
//! ... in the test class's namespace so that the code under test calls the
//! mocked functions without a change. Rust has no namespaced function
//! fallback: callers call this module's functions (or read
//! [`php2rs_compatibility_tools::value::clock`]) directly, so `register()` has nothing to do and is
//! not ported.
//!
//! `date()` reads the default time zone of `php-date`
//! ([`php2rs_compatibility_tools::date::date_default_timezone_get`]); `strtotime()` is
//! [`php2rs_compatibility_tools::value::dateparse::strtotime`], which reads texts in UTC and
//! refuses ([`Unsupported`]) the texts it does not know.
//!
//! With the feature `clock`, this module's functions follow the
//! `MockClock` that is set as the global clock
//! (`symfony_clock::Clock::set()`) after the mock is enabled, for example
//! by `ClockSensitiveTrait::mock_time()`. Code that reads
//! [`php2rs_compatibility_tools::value::clock`] itself does not follow it. The global clock is
//! the one of the process, not of the thread.
//!
//! Upstream: symfony/phpunit-bridge ClockMock.php

use std::cell::RefCell;
use std::fmt;
use std::sync::LazyLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use php2rs_compatibility_tools::date::{DateTimeImmutable, date_default_timezone_get};
use php2rs_compatibility_tools::value::clock::{self, MockClock};
pub use php2rs_compatibility_tools::value::dateparse::Unsupported;

thread_local! {
    /// The guard of the clock `with_clock_mock()` set on this thread.
    static GUARD: RefCell<Option<MockClock>> = const { RefCell::new(None) };
}

#[cfg(feature = "clock")]
thread_local! {
    /// `ClockMock::$initialGlobalClock`.
    static INITIAL_GLOBAL_CLOCK: RefCell<Option<symfony_clock::SharedClock>> =
        const { RefCell::new(None) };
}

/// `getMockClock()`: calls `f` with the global clock when it is a
/// `MockClock` that was set after enabling the mock.
#[cfg(feature = "clock")]
fn with_global_mock_clock<R>(f: impl FnOnce(&symfony_clock::MockClock) -> R) -> Option<R> {
    if GUARD.with(|guard| guard.borrow().is_none()) {
        return None;
    }
    let clock = symfony_clock::Clock::get();
    let is_initial = INITIAL_GLOBAL_CLOCK.with(|initial| {
        initial
            .borrow()
            .as_ref()
            .is_some_and(|initial| std::sync::Arc::ptr_eq(initial, &clock))
    });
    if is_initial {
        return None;
    }
    clock.downcast_ref::<symfony_clock::MockClock>().map(f)
}

/// Keeps the global clock of the time when the mock is enabled.
fn save_global_clock() {
    #[cfg(feature = "clock")]
    INITIAL_GLOBAL_CLOCK.with(|initial| {
        *initial.borrow_mut() = Some(symfony_clock::Clock::get());
    });
}

/// `now()` of the global `MockClock`, if it is followed.
fn global_now() -> Option<f64> {
    #[cfg(feature = "clock")]
    return with_global_mock_clock(|clock| {
        let now = clock.now();
        float(now.get_timestamp()) + f64::from(now.get_microsecond()) / 1_000_000.0
    });
    #[cfg(not(feature = "clock"))]
    None
}

/// `$clock->sleep($seconds)` on the global `MockClock`; `false` when it is
/// not followed.
#[cfg(feature = "clock")]
fn global_sleep(seconds: f64) -> Result<bool, ClockMockError> {
    with_global_mock_clock(|clock| clock.sleep(seconds))
        .transpose()
        .map(|slept| slept.is_some())
        .map_err(|error| ClockMockError::Date(error.to_string()))
}

#[cfg(not(feature = "clock"))]
#[expect(
    clippy::unnecessary_wraps,
    reason = "the function of the feature `clock` can fail"
)]
const fn global_sleep(_seconds: f64) -> Result<bool, ClockMockError> {
    Ok(false)
}

/// The exceptions the clock functions throw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClockMockError {
    /// PHP's `\ValueError`: `sleep()` or `usleep()` of a negative time on
    /// the real clock.
    ValueError(String),
    /// The date exception of the global `MockClock`'s `sleep()`.
    Date(String),
}

impl ClockMockError {
    /// The PHP exception's message.
    pub fn message(&self) -> &str {
        match self {
            Self::ValueError(message) | Self::Date(message) => message,
        }
    }
}

impl fmt::Display for ClockMockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for ClockMockError {}

/// `ClockMock::withClockMock($now)`: `Some(now)` fixes the clock of this
/// thread at `now` (seconds since the epoch, with a fraction); `None`
/// (PHP's `false`) gives the real clock back. A second call replaces the
/// clock the first one set.
pub fn with_clock_mock(now: Option<f64>) {
    save_global_clock();
    GUARD.with(|guard| {
        // Restore the clock in place before this module's first call, so
        // that the new guard restores that one in its turn.
        drop(guard.borrow_mut().take());
        if let Some(now) = now {
            *guard.borrow_mut() = Some(clock::mock_at(now));
        }
    });
}

/// `ClockMock::withClockMock(true)`: fixes the clock of this thread at the
/// real current time.
pub fn with_clock_mock_now() {
    save_global_clock();
    GUARD.with(|guard| {
        drop(guard.borrow_mut().take());
        *guard.borrow_mut() = Some(clock::mock_at(clock::microtime()));
    });
}

/// `ClockMock::withClockMock()`: whether the clock of this thread is
/// mocked.
pub fn is_clock_mocked() -> bool {
    clock::is_mocked()
}

/// The mocked clock, if any.
fn mocked() -> Option<f64> {
    clock::is_mocked().then(|| global_now().unwrap_or_else(clock::microtime))
}

/// `(int) $float`: the integer part (saturating, as PHP 8 on 64-bit for
/// finite values in range).
#[expect(
    clippy::cast_possible_truncation,
    reason = "PHP's (int) cast truncates toward zero"
)]
const fn int(value: f64) -> i64 {
    value as i64
}

#[expect(
    clippy::cast_precision_loss,
    reason = "PHP subtracts (int) from a float"
)]
const fn float(value: i64) -> f64 {
    value as f64
}

/// `time()`.
pub fn time() -> i64 {
    global_now().map_or_else(clock::time, int)
}

/// `sleep($seconds)`: on a mocked clock, moves it forward by `$seconds`
/// and returns 0 at once; on the real clock, sleeps.
///
/// # Errors
///
/// PHP's `\ValueError` for a negative time on the real clock.
pub fn sleep(seconds: i64) -> Result<i64, ClockMockError> {
    if clock::is_mocked() {
        if !global_sleep(float(seconds))? {
            clock::sleep(seconds);
        }
        return Ok(0);
    }
    let seconds = u64::try_from(seconds).map_err(|_| {
        ClockMockError::ValueError(
            "sleep(): Argument #1 ($seconds) must be greater than or equal to 0".to_owned(),
        )
    })?;
    std::thread::sleep(Duration::from_secs(seconds));
    Ok(0)
}

/// `usleep($microseconds)`: on a mocked clock, moves it forward by
/// `$microseconds / 1000000`; on the real clock, sleeps.
///
/// # Errors
///
/// PHP's `\ValueError` for a negative time on the real clock.
pub fn usleep(microseconds: i64) -> Result<(), ClockMockError> {
    if clock::is_mocked() {
        if !global_sleep(float(microseconds) / 1_000_000.0)? {
            clock::usleep(microseconds);
        }
        return Ok(());
    }
    let microseconds = u64::try_from(microseconds).map_err(|_| {
        ClockMockError::ValueError(
            "usleep(): Argument #1 ($microseconds) must be greater than or equal to 0".to_owned(),
        )
    })?;
    std::thread::sleep(Duration::from_micros(microseconds));
    Ok(())
}

/// What `microtime()` returns: the `"msec sec"` string or the float.
#[derive(Debug, Clone, PartialEq)]
pub enum Microtime {
    /// `microtime()`: `"0.12500000 1234567890"`.
    String(String),
    /// `microtime(true)`.
    Float(f64),
}

impl Microtime {
    /// The string form, for `microtime(false)`.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(text) => Some(text),
            Self::Float(_) => None,
        }
    }

    /// The float, for `microtime(true)`.
    pub const fn as_float(&self) -> Option<f64> {
        match self {
            Self::String(_) => None,
            Self::Float(value) => Some(*value),
        }
    }
}

impl PartialEq<&str> for Microtime {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == Some(*other)
    }
}

impl PartialEq<f64> for Microtime {
    fn eq(&self, other: &f64) -> bool {
        self.as_float() == Some(*other)
    }
}

/// `microtime($asFloat)`.
pub fn microtime(as_float: bool) -> Microtime {
    match mocked() {
        Some(now) if as_float => Microtime::Float(now),
        Some(now) => {
            let seconds = int(now);
            Microtime::String(format!("{:.6}00 {seconds}", now - float(seconds)))
        }
        None => {
            if as_float {
                return Microtime::Float(clock::microtime());
            }
            let (seconds, microseconds) = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or((0, 0), |elapsed| {
                    (elapsed.as_secs(), elapsed.subsec_micros())
                });
            Microtime::String(format!("0.{microseconds:06}00 {seconds}"))
        }
    }
}

/// `date($format, $timestamp)`: the timestamp (the clock's `time()` when
/// `None`) in the default time zone.
pub fn date(format: &str, timestamp: Option<i64>) -> String {
    let timestamp = timestamp.unwrap_or_else(time);
    DateTimeImmutable::from_parts(timestamp, 0, date_default_timezone_get()).format(format)
}

/// `gmdate($format, $timestamp)`: the timestamp (the clock's `time()` when
/// `None`) in UTC, `T` being "GMT".
pub fn gmdate(format: &str, timestamp: Option<i64>) -> String {
    php2rs_compatibility_tools::value::datetime::gmdate(format, timestamp.unwrap_or_else(time))
}

/// What `hrtime()` returns: `[seconds, nanoseconds]` or the nanoseconds as
/// one number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HrTime {
    /// `hrtime()`.
    Array([i64; 2]),
    /// `hrtime(true)`.
    Number(i64),
}

impl HrTime {
    /// `[seconds, nanoseconds]`, for `hrtime(false)`.
    pub const fn as_array(&self) -> Option<[i64; 2]> {
        match self {
            Self::Array(array) => Some(*array),
            Self::Number(_) => None,
        }
    }

    /// The nanoseconds, for `hrtime(true)`.
    pub const fn as_number(&self) -> Option<i64> {
        match self {
            Self::Array(_) => None,
            Self::Number(number) => Some(*number),
        }
    }
}

impl PartialEq<[i64; 2]> for HrTime {
    fn eq(&self, other: &[i64; 2]) -> bool {
        self.as_array() == Some(*other)
    }
}

impl PartialEq<i64> for HrTime {
    fn eq(&self, other: &i64) -> bool {
        self.as_number() == Some(*other)
    }
}

/// The real high-resolution clock, in nanoseconds. PHP counts from an
/// arbitrary point (the system's monotonic clock); this one counts from
/// the epoch as the system clock read it at the first call, and moves
/// forward monotonically from there.
fn real_hrtime() -> i64 {
    static START: LazyLock<(Instant, u128)> = LazyLock::new(|| {
        let since_epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        (Instant::now(), since_epoch)
    });
    let (instant, since_epoch) = *START;
    i64::try_from(since_epoch.saturating_add(instant.elapsed().as_nanos())).unwrap_or(i64::MAX)
}

/// `(int) $string` for a decimal number: its leading integer, saturating.
fn int_of_numeric(text: &str) -> i64 {
    let (negative, digits) = text
        .strip_prefix('-')
        .map_or((false, text), |rest| (true, rest));
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    let digits = digits.get(..end).unwrap_or_default();
    let parsed = if negative {
        format!("-{digits}").parse::<i64>()
    } else {
        digits.parse::<i64>()
    };
    parsed.unwrap_or(match (digits.is_empty(), negative) {
        (true, _) => 0,
        (false, true) => i64::MIN,
        (false, false) => i64::MAX,
    })
}

/// `hrtime($asNumber)`.
pub fn hrtime(as_number: bool) -> HrTime {
    let Some(now) = mocked() else {
        let nanoseconds = real_hrtime();
        return if as_number {
            HrTime::Number(nanoseconds)
        } else {
            HrTime::Array([nanoseconds / 1_000_000_000, nanoseconds % 1_000_000_000])
        };
    };
    let seconds = int(now);
    let nanoseconds = int((now - float(seconds)) * 1_000_000_000.0);
    if as_number {
        HrTime::Number(int_of_numeric(&format!("{seconds}{nanoseconds:09}")))
    } else {
        HrTime::Array([seconds, nanoseconds])
    }
}

/// `strtotime($datetime, $timestamp)`: `Ok(None)` is PHP's `false`; the
/// base is the clock's `time()` when `None`.
///
/// # Errors
///
/// [`Unsupported`] for a text the date parser of `php-value` does not
/// read.
pub fn strtotime(
    datetime: impl AsRef<[u8]>,
    timestamp: Option<i64>,
) -> Result<Option<i64>, Unsupported> {
    php2rs_compatibility_tools::value::dateparse::strtotime(
        datetime.as_ref(),
        timestamp.unwrap_or_else(time),
    )
}
