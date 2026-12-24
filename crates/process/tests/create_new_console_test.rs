//! Port of `CreateNewConsoleTest`. `php` is this crate's stand-in, found in
//! `PATH` as on PHP's test run.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/process Tests/CreateNewConsoleTest.php

use std::time::Instant;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_process::Process;

use crate::support::{put_php_in_path, tests_dir};

fn options() -> PhpArray {
    let mut options = PhpArray::new();
    options.insert(Key::from("create_new_console"), Value::Bool(true));
    options
}

#[test]
fn testOptionCreateNewConsole() {
    // expectNotToPerformAssertions()
    put_php_in_path();
    let process = Process::new(["php", &format!("{}/ThreeSecondProcess.php", tests_dir())]);
    process.set_options(&options()).unwrap();
    process.disable_output().unwrap();
    if let Err(e) = process.start() {
        panic!("{e}");
    }
}

#[test]
fn testItReturnsFastAfterStart() {
    // The started process must run in background after the main has
    // finished but that can't be tested with PHPUnit
    put_php_in_path();
    let start_time = Instant::now();
    let process = Process::new(["php", &format!("{}/ThreeSecondProcess.php", tests_dir())]);
    process.set_options(&options()).unwrap();
    process.disable_output().unwrap();
    process.start().unwrap();
    assert!(start_time.elapsed().as_secs_f64() * 1000.0 < 3000.0);
}
