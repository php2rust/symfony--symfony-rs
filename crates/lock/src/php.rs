//! The PHP built-ins symfony/lock calls: `microtime(true)`, `usleep()`,
//! `random_int()`, `random_bytes()` and `hash('sha256', ..., true)`.
//!
//! The clock is php-value's: a test mocks it as symfony/phpunit-bridge's
//! `ClockMock` does for a `time-sensitive` test, and then `sleep()` and
//! `usleep()` move the mocked clock instead of waiting.
//!
//! Upstream: none

use std::thread;
use std::time::Duration;

use php2rs_compatibility_tools::value::clock;
use sha2::{Digest, Sha256};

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

/// `usleep($microseconds)`.
pub fn usleep(microseconds: i64) {
    if clock::is_mocked() {
        clock::usleep(microseconds);
    } else if let Ok(microseconds) = u64::try_from(microseconds) {
        thread::sleep(Duration::from_micros(microseconds));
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

/// `random_int($min, $max)` for `$min <= $max`: uniform, by rejection of
/// the values above the largest multiple of the range.
pub fn random_int(min: i64, max: i64) -> i64 {
    let range = max.abs_diff(min).wrapping_add(1);
    if range == 0 {
        // The whole i64 range.
        return i64::from_ne_bytes(word());
    }
    let limit = u64::MAX - (u64::MAX % range);
    loop {
        let value = u64::from_ne_bytes(word());
        if value < limit {
            return min.wrapping_add_unsigned(value % range);
        }
    }
}

fn word() -> [u8; 8] {
    let mut word = [0; 8];
    word.copy_from_slice(&random_bytes(8));
    word
}

/// `hash('sha256', $data, true)`.
pub fn sha256(data: &[u8]) -> Vec<u8> {
    Sha256::digest(data).to_vec()
}

/// `bin2hex($bytes)`: lower-case hex.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, b| {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
        out
    })
}

/// `hash('sha256', $data)`: lower-case hex.
pub fn sha256_hex(data: &[u8]) -> String {
    hex(&sha256(data))
}

/// `sha1($data)`: lower-case hex.
#[cfg(any(feature = "redis", feature = "zookeeper"))]
pub fn sha1_hex(data: &[u8]) -> String {
    use sha1::{Digest as _, Sha1};
    hex(&Sha1::digest(data))
}

/// `time()`: the Unix time in seconds.
pub fn time() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// A float as PHP's string conversion writes it (`10`, `0.1`).
pub fn float_to_string(value: f64) -> String {
    php2rs_compatibility_tools::value::Value::Float(value)
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// `base64_encode($bytes)`.
pub fn base64_encode(bytes: &[u8]) -> String {
    php2rs_compatibility_tools::value::base64::encode(bytes)
}

/// `sys_get_temp_dir()`: `$TMPDIR` (without a trailing slash) or `/tmp`;
/// on Windows `GetTempPath()` without its trailing `\\`.
pub fn sys_get_temp_dir() -> String {
    let dir = std::env::temp_dir().to_string_lossy().into_owned();
    let separators: &[char] = if cfg!(windows) { &['/', '\\'] } else { &['/'] };
    match dir.trim_end_matches(separators) {
        "" => "/".to_owned(),
        trimmed => trimmed.to_owned(),
    }
}

/// `is_writable($path)`: `access($path, W_OK)` for this process's
/// effective user and groups (read from `/proc/self/status`; a process
/// without it is treated as the owner).
#[cfg(unix)]
pub fn is_writable(path: &str) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    let Some((uid, groups)) = credentials() else {
        return metadata.mode() & 0o200 != 0;
    };
    if uid == 0 {
        return true;
    }
    let mode = metadata.mode();
    if metadata.uid() == uid {
        mode & 0o200 != 0
    } else if groups.contains(&metadata.gid()) {
        mode & 0o020 != 0
    } else {
        mode & 0o002 != 0
    }
}

/// `is_writable($path)` on Windows: an existing file without the
/// read-only attribute, or a directory (Windows ignores the attribute
/// on directories), as PHP's `access(W_OK)` there.
#[cfg(not(unix))]
pub fn is_writable(path: &str) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_dir() || !m.permissions().readonly())
}

/// The effective user id and the group ids of this process.
#[cfg(unix)]
fn credentials() -> Option<(u32, Vec<u32>)> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let field = |name: &str| {
        status
            .lines()
            .find_map(|line| line.strip_prefix(name))
            .map(|rest| {
                rest.split_whitespace()
                    .filter_map(|id| id.parse::<u32>().ok())
                    .collect::<Vec<_>>()
            })
    };
    let uid = *field("Uid:")?.get(1)?;
    let mut groups = field("Groups:").unwrap_or_default();
    groups.extend(field("Gid:")?.get(1));
    Some((uid, groups))
}

/// The text of a failed call's error, as PHP's warnings give it
/// (`strerror()`, without Rust's `(os error N)`; on Windows Rust has the
/// system's text instead of the C library's).
pub fn strerror(error: &std::io::Error) -> String {
    if cfg!(windows) {
        match error.kind() {
            std::io::ErrorKind::NotFound => return "No such file or directory".to_owned(),
            std::io::ErrorKind::PermissionDenied => return "Permission denied".to_owned(),
            _ => {}
        }
    }
    let text = error.to_string();
    match text.find(" (os error ") {
        Some(end) => text[..end].to_owned(),
        None => text,
    }
}
