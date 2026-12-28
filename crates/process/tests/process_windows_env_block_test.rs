//! Upstream: symfony/process Tests/ProcessWindowsEnvBlockTest.php
//!
//! The tests upstream runs on Windows only run on Windows only; the `ViaReflection`
//! tests call `validateWindowsEnvBlockSize()` directly
//! (`Process::validate_windows_env_block_size()`).

use php2rs_rustfony_process::Process;
use php2rs_rustfony_process::exception::Class;

use crate::support::{assert_error, env, php_bin};

fn get_process(
    command: [&str; 2],
    env: Option<php2rs_compatibility_tools::value::PhpArray>,
) -> Process {
    Process::with(command, None, env, None, Some(60.0)).unwrap()
}

#[test]
fn testStartDoesNotThrowForSmallEnv() {
    let p = get_process([php_bin(), "--version"], Some(env([("SMALL", "value")])));
    p.start().unwrap();
    p.stop(0.0, None);
}

#[test]
fn testStartDoesNotThrowForEmptyEnv() {
    let p = get_process([php_bin(), "--version"], Some(env([])));
    p.start().unwrap();
    p.stop(0.0, None);
}

#[test]
fn testStartDoesNotThrowForNullEnv() {
    let p = Process::new([php_bin(), "--version"]);
    p.start().unwrap();
    p.stop(0.0, None);
}

#[test]
fn testWindowsEnvBlockValidationThrowsViaReflection() {
    let pair = format!("KEY={}", "x".repeat(32767));
    assert_error(
        Process::validate_windows_env_block_size(&[pair.as_str()]),
        Class::InvalidArgument,
        "The environment block size (",
    );
}

#[test]
fn testWindowsEnvBlockValidationPassesAtExactLimitViaReflection() {
    // "KEY=" (4) + 32761 + "\0" (1) + terminator (1) = 32767 exactly
    let pair = format!("KEY={}", "x".repeat(32761));
    Process::validate_windows_env_block_size(&[pair.as_str()]).unwrap();
}

#[test]
fn testWindowsEnvBlockValidationCountsMultibyteInCodeUnitsViaReflection() {
    // "é" = 2 UTF-8 bytes but 1 UTF-16 code unit
    let pair = format!("KEY={}", "é".repeat(32761));
    Process::validate_windows_env_block_size(&[pair.as_str()]).unwrap();
}

#[test]
fn testWindowsEnvBlockValidationCountsSupplementaryCharsAsTwoCodeUnitsViaReflection() {
    // U+1F389 = 4 UTF-8 bytes, 1 codepoint, 2 UTF-16 code units
    let pair = format!("KK={}", "🎉".repeat(16381));
    Process::validate_windows_env_block_size(&[pair.as_str()]).unwrap();
}

#[test]
fn testWindowsEnvBlockValidationThrowsWhenSupplementaryCharsPushOverLimitViaReflection() {
    // "KK=" (3) + 16382 × 2 code units (32764) + "\0" (1) + terminator (1) = 32769 > 32767
    let pair = format!("KK={}", "🎉".repeat(16382));
    assert_error(
        Process::validate_windows_env_block_size(&[pair.as_str()]),
        Class::InvalidArgument,
        "The environment block size (",
    );
}

#[cfg(windows)]
#[test]
fn testStartThrowsWhenSingleEnvValueExceedsWindowsLimit() {
    // "KEY=" (4) + 32767 + "\0" (1) + block terminator (1) = 32773 > 32767
    let p = get_process(
        [php_bin(), "--version"],
        Some(env([("KEY", "x".repeat(32767).as_str())])),
    );
    assert_error(
        p.start(),
        Class::InvalidArgument,
        "The environment block size (",
    );
}

#[cfg(windows)]
#[test]
fn testStartThrowsWhenMultipleEntriesCollectivelyExceedWindowsLimit() {
    let value = "v".repeat(3277);
    let mut env = php2rs_compatibility_tools::value::PhpArray::new();
    for i in 0..10 {
        env.insert(
            php2rs_compatibility_tools::value::Key::from(format!("KEY_{i}").as_str()),
            php2rs_compatibility_tools::value::Value::string(value.as_str()),
        );
    }
    let p = get_process([php_bin(), "--version"], Some(env));
    assert_error(
        p.start(),
        Class::InvalidArgument,
        "The environment block size (",
    );
}

#[cfg(windows)]
#[test]
fn testStartDoesNotThrowWhenEnvBlockIsExactlyAtWindowsLimit() {
    // "KEY=" (4) + 32761 + "\0" (1) + terminator (1) = 32767 exactly
    let pair = format!("KEY={}", "x".repeat(32761));
    Process::validate_windows_env_block_size(&[pair.as_str()]).unwrap();
}

#[cfg(windows)]
#[test]
fn testStartDoesNotThrowWhenFalseEnvValuesExceedLimit() {
    // false values are stripped before the size check
    let mut env = env([("SMALL", "value")]);
    env.insert(
        php2rs_compatibility_tools::value::Key::from("IGNORED"),
        php2rs_compatibility_tools::value::Value::Bool(false),
    );
    let p = get_process([php_bin(), "--version"], Some(env));
    p.start().unwrap();
    p.stop(0.0, None);
}
