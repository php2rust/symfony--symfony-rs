//! Upstream: symfony/process Tests/ExecutableFinderTest.php
//!
//! `\PHP_BINARY` is the `php` stand-in this crate builds
//! (`support::php_bin()`). `putenv()` changes the thread's environment
//! overlay (`symfony_process::env`), so no `tearDown()` is needed.
//! testFindWithOpenBaseDir (PHP's `open_basedir`) and the two Windows
//! tests are n/a.

use std::os::unix::fs::PermissionsExt;

use symfony_process::ExecutableFinder;
use symfony_process::env::putenv;

use crate::support::{php_bin, upstream_tests_dir};

fn php_binary_name() -> &'static str {
    php_value::path::basename_str(php_bin())
}

fn php_binary_dir() -> String {
    php_value::path::dirname_str(php_bin())
}

#[test]
fn testFind() {
    putenv("PATH", Some(&php_binary_dir()));

    let finder = ExecutableFinder::new();
    let result = finder.find(php_binary_name(), None, &[]);

    assert_eq!(Some(php_bin().to_owned()), result);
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

    assert_eq!(Some(php_bin().to_owned()), result);
}

#[test]
fn testFindWithoutSuffix() {
    let Some(tests) = upstream_tests_dir() else {
        return;
    };
    let fixtures_dir = format!("{}/Fixtures", tests.display());
    let name = "executable_without_suffix";

    let finder = ExecutableFinder::new();
    let result = finder.find(name, None, &[fixtures_dir.as_str()]);

    assert_eq!(Some(format!("{fixtures_dir}/{name}")), result);
}

#[test]
fn testFindWithAddedSuffixes() {
    let Some(tests) = upstream_tests_dir() else {
        return;
    };
    let fixtures_dir = format!("{}/Fixtures", tests.display());
    let name = "executable_with_added_suffix";
    let suffix = ".foo";

    let mut finder = ExecutableFinder::new();
    finder.add_suffix(suffix);

    let result = finder.find(name, None, &[fixtures_dir.as_str()]);

    assert_eq!(Some(format!("{fixtures_dir}/{name}{suffix}")), result);
}

#[test]
fn testEmptyDirInPath() {
    putenv("PATH", Some(&format!("{}:", php_binary_dir())));

    std::fs::write("executable", "").unwrap();
    std::fs::set_permissions("executable", std::fs::Permissions::from_mode(0o700)).unwrap();

    let finder = ExecutableFinder::new();
    let result = finder.find("executable", None, &[]);
    std::fs::remove_file("executable").unwrap();

    assert_eq!(Some("./executable".to_owned()), result);
}
