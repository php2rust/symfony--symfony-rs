//! Port of Command/DebugAssetsMapperCommandTest.php, on the test kernel of
//! `kernel.rs`.
//!
//! Upstream: symfony/asset-mapper Tests/Command/DebugAssetsMapperCommandTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use crate::common::TestResult;
use crate::kernel::{AssetMapperTestAppKernel, lock};

fn tester() -> Result<CommandTester, Box<dyn std::error::Error + Send + Sync>> {
    let kernel = AssetMapperTestAppKernel::boot();
    let mut application = kernel.application();
    let command = application.find("debug:asset-map")?;
    Ok(CommandTester::new(command))
}

fn input(entries: &[(&str, Value)]) -> PhpArray {
    let mut input = PhpArray::new();
    for (key, value) in entries {
        input.insert(*key, value.clone());
    }
    input
}

#[test]
fn testCommandDumpsInformation() -> TestResult {
    let _lock = lock();
    let mut tester = tester()?;
    let res = tester.execute(PhpArray::new(), ExecuteOptions::default())?;
    assert_eq!(0, res);

    let display = tester.get_display(false)?;
    assert!(display.contains("dir1"));
    assert!(display.contains("subdir/file6.js"));
    assert!(display.contains("dir2/subdir/file6.js"));
    Ok(())
}

#[test]
fn testCommandFiltersName() -> TestResult {
    let _lock = lock();
    let mut tester = tester()?;
    let res = tester.execute(
        input(&[("name", Value::from("stimulus"))]),
        ExecuteOptions::default(),
    )?;

    assert_eq!(0, res);
    let display = tester.get_display(false)?;
    assert!(display.contains("stimulus"));
    assert!(!display.contains("lodash"));

    let res = tester.execute(
        input(&[("name", Value::from("lodash"))]),
        ExecuteOptions::default(),
    )?;
    assert_eq!(0, res);
    let display = tester.get_display(false)?;
    assert!(!display.contains("stimulus"));
    assert!(display.contains("lodash"));
    Ok(())
}

#[test]
fn testCommandFiltersExtension() -> TestResult {
    let _lock = lock();
    let mut tester = tester()?;
    let res = tester.execute(
        input(&[("--ext", Value::from("css"))]),
        ExecuteOptions::default(),
    )?;

    assert_eq!(0, res);
    let display = tester.get_display(false)?;
    assert!(!display.contains(".js"));

    assert!(display.contains("file1.css"));
    assert!(display.contains("file3.css"));
    Ok(())
}

#[test]
fn testCommandFiltersVendor() -> TestResult {
    let _lock = lock();
    let kernel = AssetMapperTestAppKernel::boot();
    let mut application = kernel.application();
    let command = application.find("debug:asset-map")?;

    let mut tester = CommandTester::new(command.clone());
    let res = tester.execute(
        input(&[("--vendor", Value::Bool(true))]),
        ExecuteOptions::default(),
    )?;

    assert_eq!(0, res);
    let display = tester.get_display(false)?;
    assert!(display.contains("vendor/lodash/"));
    assert!(display.contains("@hotwired/stimulus"));
    assert!(!display.contains("dir2/"));

    let mut tester = CommandTester::new(command);
    let res = tester.execute(
        input(&[("--no-vendor", Value::Bool(true))]),
        ExecuteOptions::default(),
    )?;

    assert_eq!(0, res);
    let display = tester.get_display(false)?;
    assert!(!display.contains("vendor/lodash/"));
    assert!(!display.contains("@hotwired/stimulus"));
    assert!(display.contains("dir2/"));
    Ok(())
}
