//! The PHP built-ins symfony/semaphore calls: `microtime(true)`,
//! `random_bytes()`, `random_int()`, `base64_encode()` and `sha1()`.
//!
//! The clock is php-value's: a test mocks it as symfony/phpunit-bridge's
//! `ClockMock` does for a `time-sensitive` test, and then `sleep()` moves
//! the mocked clock instead of waiting.
//!
//! Upstream: none

use std::thread;
use std::time::Duration;

use php2rs_compatibility_tools::value::clock;

/// `microtime(true)`.
pub fn microtime() -> f64 {
    clock::microtime()
}

/// `sleep($seconds)`.
pub fn sleep(seconds: i64) {
    if clock::is_mocked() {
        clock::sleep(seconds);
    } else if let Ok(seconds) = u64::try_from(seconds) {
        thread::sleep(Duration::from_secs(seconds));
    }
}

/// `random_bytes($length)`: bytes from the OS CSPRNG, as PHP reads them.
/// PHP throws `\Random\RandomException` when the OS has no randomness;
/// that is a panic here, as no caller of this crate catches it.
///
/// # Panics
///
/// When the OS CSPRNG fails.
#[expect(
    clippy::expect_used,
    reason = "PHP throws an uncaught \\Random\\RandomException when the OS CSPRNG fails"
)]
pub fn random_bytes(length: usize) -> Vec<u8> {
    let mut bytes = vec![0; length];
    getrandom::fill(&mut bytes).expect("Could not gather sufficient random data");
    bytes
}

/// `random_int($min, $max)` for `0 <= $min <= $max`: uniform, by
/// rejection of the values above the largest multiple of the range.
pub fn random_int(min: u64, max: u64) -> u64 {
    let range = max.saturating_sub(min).wrapping_add(1);
    if range == 0 {
        return word();
    }
    let limit = u64::MAX - (u64::MAX % range);
    loop {
        let value = word();
        if value < limit {
            return min + value % range;
        }
    }
}

fn word() -> u64 {
    let mut word = [0; 8];
    word.copy_from_slice(&random_bytes(8));
    u64::from_ne_bytes(word)
}

/// `base64_encode($bytes)`.
pub fn base64_encode(bytes: &[u8]) -> String {
    php2rs_compatibility_tools::value::base64::encode(bytes)
}

/// `sha1($data)`: lower-case hex.
#[cfg(feature = "redis")]
pub fn sha1_hex(data: &[u8]) -> String {
    use std::fmt::Write as _;

    use sha1::{Digest as _, Sha1};
    Sha1::digest(data).iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}
