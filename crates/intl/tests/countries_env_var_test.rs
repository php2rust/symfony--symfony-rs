//! `putenv()` before the first `Countries` call: here the test binary runs
//! `childExistsXk` again in a new process with the variable set (setting
//! it in this process would need `unsafe`), and that child prints
//! `Countries::exists('XK')`.
//!
//! Upstream: symfony/intl Tests/CountriesEnvVarTest.php
#![allow(clippy::expect_used)]

use std::env;
use std::process::Command;

use php2rs_rustfony_intl::Countries;

const VARIABLE: &str = "SYMFONY_INTL_WITH_USER_ASSIGNED";

/// `Countries::exists('XK')` in a new process, with the variable set to
/// `value` or removed.
fn exists_xk(value: Option<&str>) -> bool {
    let mut command = Command::new(env::current_exe().expect("the test binary"));
    command.args([
        "countries_env_var_test::childExistsXk",
        "--exact",
        "--ignored",
        "--nocapture",
        "--test-threads=1",
    ]);
    match value {
        Some(value) => command.env(VARIABLE, value),
        None => command.env_remove(VARIABLE),
    };
    let output = command.output().expect("the child test");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    if stdout.contains("XK exists: true") {
        true
    } else {
        assert!(stdout.contains("XK exists: false"), "{stdout}");
        false
    }
}

/// The child: run by `exists_xk()` only.
#[test]
#[ignore = "run by the tests of this module in a new process"]
fn childExistsXk() {
    println!("XK exists: {}", Countries::exists("XK").expect("exists"));
}

#[test]
fn testWhenEnvVarNotSet() {
    assert!(!exists_xk(None));
}

#[test]
fn testWhenEnvVarSetFalse() {
    assert!(!exists_xk(Some("false")));
}

#[test]
fn testWhenEnvVarSetTrue() {
    assert!(exists_xk(Some("true")));
}
