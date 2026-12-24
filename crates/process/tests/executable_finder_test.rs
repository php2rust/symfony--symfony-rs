//! Upstream: symfony/process Tests/ExecutableFinderTest.php
//!
//! `\PHP_BINARY` is the `php` stand-in this crate builds
//! (`support::php_bin()`). `putenv()` changes the thread's environment
//! overlay (`php2rs_rustfony_process::env`), so no `tearDown()` is needed.
//! testFindWithOpenBaseDir (PHP's `open_basedir`) is n/a; the two
//! Windows tests run on Windows only, as upstream's.

use php2rs_rustfony_process::ExecutableFinder;
use php2rs_rustfony_process::env::putenv;

use crate::support::{basename, dirname, php_bin, upstream_tests_dir};

/// `basename(\PHP_BINARY, '.exe')` on Windows.
fn php_binary_name() -> &'static str {
    let name = basename(php_bin());
    name.strip_suffix(".exe").unwrap_or(name)
}

/// `\DIRECTORY_SEPARATOR`.
const SEP: &str = if cfg!(windows) { "\\" } else { "/" };

/// `\PATH_SEPARATOR`.
const PATH_SEP: &str = if cfg!(windows) { ";" } else { ":" };

/// `assertSamePath()`: without case on Windows.
#[track_caller]
fn assert_same_path(expected: Option<&str>, tested: Option<&str>) {
    if cfg!(windows) {
        assert_eq!(
            expected.map(str::to_lowercase),
            tested.map(str::to_lowercase)
        );
    } else {
        assert_eq!(expected, tested);
    }
}

fn php_binary_dir() -> String {
    dirname(php_bin())
}

#[test]
fn testFind() {
    putenv("PATH", Some(&php_binary_dir()));

    let finder = ExecutableFinder::new();
    let result = finder.find(php_binary_name(), None, &[]);

    assert_same_path(Some(php_bin()), result.as_deref());
}

#[test]
fn testFindWithDefault() {
    let expected = "defaultValue";

    putenv("PATH", Some(""));

    let finder = ExecutableFinder::new();
    let result = finder.find("foo", Some(expected), &[]);

    assert_eq!(Some(expected.to_owned()), result);
}

#[test]
fn testFindWithNullAsDefault() {
    putenv("PATH", Some(""));

    let finder = ExecutableFinder::new();

    let result = finder.find("foo", None, &[]);

    assert_eq!(None, result);
}

#[test]
fn testFindWithExtraDirs() {
    putenv("PATH", Some(""));

    let extra_dirs = php_binary_dir();

    let finder = ExecutableFinder::new();
    let result = finder.find(php_binary_name(), None, &[extra_dirs.as_str()]);

    assert_same_path(Some(php_bin()), result.as_deref());
}

#[test]
fn testFindWithoutSuffix() {
    let Some(tests) = upstream_tests_dir() else {
        return;
    };
    let fixtures_dir = format!("{}{SEP}Fixtures", tests.display());
    let name = "executable_without_suffix";

    let finder = ExecutableFinder::new();
    let result = finder.find(name, None, &[fixtures_dir.as_str()]);

    assert_same_path(
        Some(&format!("{fixtures_dir}{SEP}{name}")),
        result.as_deref(),
    );
}

#[test]
fn testFindWithAddedSuffixes() {
    let Some(tests) = upstream_tests_dir() else {
        return;
    };
    let fixtures_dir = format!("{}{SEP}Fixtures", tests.display());
    let name = "executable_with_added_suffix";
    let suffix = ".foo";

    let mut finder = ExecutableFinder::new();
    finder.add_suffix(suffix);

    let result = finder.find(name, None, &[fixtures_dir.as_str()]);

    assert_same_path(
        Some(&format!("{fixtures_dir}{SEP}{name}{suffix}")),
        result.as_deref(),
    );
}

#[test]
fn testEmptyDirInPath() {
    putenv("PATH", Some(&format!("{}{PATH_SEP}", php_binary_dir())));

    std::fs::write("executable", "").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions("executable", std::fs::Permissions::from_mode(0o700)).unwrap();
    }

    let finder = ExecutableFinder::new();
    let result = finder.find("executable", None, &[]);
    std::fs::remove_file("executable").unwrap();

    assert_eq!(Some(format!(".{SEP}executable")), result);
}

#[cfg(windows)]
#[test]
fn testFindBatchExecutableOnWindows() {
    let temp_dir = std::env::temp_dir()
        .canonicalize()
        .map(|p| p.display().to_string())
        .unwrap();
    let temp_dir = temp_dir
        .strip_prefix("\\\\?\\")
        .unwrap_or(&temp_dir)
        .to_owned();
    let target = format!(
        "{temp_dir}{SEP}example-windows-executable{}",
        std::process::id()
    );

    std::fs::write(&target, "").unwrap();
    std::fs::write(format!("{target}.BAT"), "").unwrap();

    putenv("PATH", Some(&temp_dir));

    let finder = ExecutableFinder::new();
    let result = finder.find(basename(&target), None, &[]);
    let _ = std::fs::remove_file(&target);
    let _ = std::fs::remove_file(format!("{target}.BAT"));

    assert_same_path(Some(&format!("{target}.BAT")), result.as_deref());
}

#[cfg(windows)]
#[test]
fn testFindBuiltInCommandOnWindows() {
    let finder = ExecutableFinder::new();
    assert_eq!(
        Some("rmdir".to_owned()),
        finder.find("RMDIR", None, &[]).map(|r| r.to_lowercase())
    );
    assert_eq!(
        Some("cd".to_owned()),
        finder.find("cd", None, &[]).map(|r| r.to_lowercase())
    );
    assert_eq!(
        Some("move".to_owned()),
        finder.find("MoVe", None, &[]).map(|r| r.to_lowercase())
    );
}
