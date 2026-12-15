//! Helpers of the tests: the `php` stand-in, upstream's Tests directory,
//! callbacks and environment arrays.
//!
//! Upstream: none

use std::fmt::Debug;
use std::path::PathBuf;

use php_value::{Key, PhpArray, Value};
use symfony_process::exception::Class;
use symfony_process::{Callback, Error};

/// `self::$phpBin`: the stand-in for PHP that this crate builds
/// (`src/bin/php.rs`).
pub fn php_bin() -> &'static str {
    env!("CARGO_BIN_EXE_php")
}

/// The directory of `php_bin()`, for tests that start `php` by name from
/// a shell command line: prepends it to `PATH` (`putenv()`), as PHP's
/// test run has `php` in `PATH`.
pub fn put_php_in_path() {
    let dir = php_value::path::dirname_str(php_bin());
    let path = symfony_process::env::getenv("PATH")
        .map_or_default(|p| String::from_utf8_lossy(&p).into_owned());
    symfony_process::env::putenv("PATH", Some(&format!("{dir}:{path}")));
}

/// `__DIR__` of the ported tests (this directory).
pub fn tests_dir() -> String {
    format!("{}/tests", env!("CARGO_MANIFEST_DIR"))
}

/// upstream's `Tests` directory, or `None` (with a note on stderr) when
/// `upstream/` is not fetched.
pub fn upstream_tests_dir() -> Option<PathBuf> {
    let dir =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../upstream/symfony/process/Tests");
    if dir.is_dir() {
        Some(dir)
    } else {
        eprintln!("skipped: upstream/symfony/process is not fetched (scripts/fetch-upstream.sh)");
        None
    }
}

/// A callback from a closure.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the callback argument is an Option"
)]
pub fn callback(
    f: impl FnMut(&str, &[u8]) -> symfony_process::Result<bool> + Send + 'static,
) -> Option<Callback> {
    Some(Box::new(f))
}

/// A PHP array of strings.
pub fn env<const N: usize>(pairs: [(&str, &str); N]) -> PhpArray {
    env_values(pairs.map(|(k, v)| (k, Value::string(v))))
}

/// A PHP array of values.
pub fn env_values<const N: usize>(pairs: [(&str, Value); N]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(Key::from(key), value);
    }
    array
}

/// `$this->expectException($class)` and `expectExceptionMessage($text)`:
/// the error's class and a message that contains `text`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the class is written in place"
)]
#[track_caller]
pub fn assert_error<T: Debug>(
    result: symfony_process::Result<T>,
    class: Class,
    message: &str,
) -> Error {
    let error = result.expect_err("an exception was expected");
    assert_eq!(&class, error.class(), "{error}");
    assert!(error.message().contains(message), "{error}");
    error
}

/// A temporary file name that does not exist (`tempnam()` then
/// `unlink()`).
pub fn temporary_name(prefix: &str) -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("{prefix}{}_{n}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
}
