//! Helpers of the tests: the `php` stand-in, upstream's Tests directory,
//! callbacks and environment arrays.
//!
//! Upstream: none

use std::fmt::Debug;
use std::path::PathBuf;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_process::exception::Class;
use php2rs_rustfony_process::{Callback, Error};

/// `self::$phpBin`: the stand-in for PHP that this crate builds
/// (`src/bin/php.rs`).
/// On Windows, with `\\` throughout, as `\PHP_BINARY` is there (Cargo
/// joins the target directory and the rest with `/`).
pub fn php_bin() -> &'static str {
    static BIN: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        let bin = env!("CARGO_BIN_EXE_php");
        if cfg!(windows) {
            bin.replace('/', "\\")
        } else {
            bin.to_owned()
        }
    });
    &BIN
}

/// `\PHP_EOL`.
pub const PHP_EOL: &str = if cfg!(windows) { "\r\n" } else { "\n" };

/// `dirname($path)` with the system's separators.
pub fn dirname(path: &str) -> String {
    std::path::Path::new(path)
        .parent()
        .map_or_else(String::new, |p| p.display().to_string())
}

/// `basename($path)` with the system's separators.
pub fn basename(path: &str) -> &str {
    std::path::Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(path)
}

/// The directory of `php_bin()`, for tests that start `php` by name from
/// a shell command line: prepends it to `PATH` (`putenv()`), as PHP's
/// test run has `php` in `PATH`.
pub fn put_php_in_path() {
    let dir = dirname(php_bin());
    let path = php2rs_rustfony_process::env::getenv("PATH")
        .map_or_default(|p| String::from_utf8_lossy(&p).into_owned());
    let separator = if cfg!(windows) { ';' } else { ':' };
    let path = format!("{dir}{separator}{path}");
    php2rs_rustfony_process::env::putenv("PATH", Some(&path));
    // PHP's CLI has the variable in $_ENV too, which Process prefers
    php2rs_rustfony_process::env::set_env("PATH", Some(Value::string(path)));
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
    f: impl FnMut(&str, &[u8]) -> php2rs_rustfony_process::Result<bool> + Send + 'static,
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
    result: php2rs_rustfony_process::Result<T>,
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
